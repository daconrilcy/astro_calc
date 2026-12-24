use super::*;

pub(crate) fn validate_public_schema(
    service: &str,
    payload: &Value,
) -> Result<(), GenerationError> {
    let version = astral_contracts::horoscope_request_contract_version(service)
        .ok_or_else(|| horoscope_error("HOROSCOPE_PAYLOAD_INVALID"))?;
    if payload.get("request_contract_version").is_none()
        || payload["request_contract_version"]
            .as_str()
            .is_some_and(|version| version.ends_with("_v2"))
    {
        return Err(GenerationError::with_details(
            GenerationErrorCode::InvalidInput,
            format!("CONTRACT_MIGRATION_REQUIRED: submit {version} with an explicit astrology profile and reference version"),
            Value::Null,
        ));
    }
    let index = match version {
        "horoscope_daily_natal_request_v3" => 0,
        "horoscope_basic_daily_natal_request_v3" => 1,
        "horoscope_premium_daily_local_request_v3" => 2,
        "horoscope_period_natal_request_v3" => 3,
        _ => return Err(horoscope_error("HOROSCOPE_PAYLOAD_INVALID")),
    };
    static SCHEMAS: OnceLock<[OnceLock<JSONSchema>; 4]> = OnceLock::new();
    let schemas = SCHEMAS.get_or_init(|| std::array::from_fn(|_| OnceLock::new()));
    let schema = schemas[index].get_or_init(|| {
        compile_schema(
            astral_contracts::horoscope_request_schema(service).expect("known horoscope schema"),
        )
    });
    if schema.is_valid(payload) {
        Ok(())
    } else {
        Err(horoscope_error("HOROSCOPE_PAYLOAD_INVALID"))
    }
}

pub(crate) fn validate_selection(
    service: &str,
    version: Option<&str>,
    profile: Option<&str>,
    reference: Option<i32>,
) -> Result<(), GenerationError> {
    let expected = astral_contracts::services::horoscope_request_contract_version(service);
    if expected.is_none()
        || version != expected
        || !matches!(profile, Some("modern" | "traditional"))
        || !reference.is_some_and(|id| id > 0)
    {
        return Err(horoscope_error("HOROSCOPE_PAYLOAD_INVALID"));
    }
    Ok(())
}

pub(crate) fn candidate_envelope(
    version: &str,
    service: &str,
    input: Value,
    request_version: Option<&str>,
    profile: Option<&str>,
    reference: Option<i32>,
    house: Option<&str>,
    offsets: Option<&HashMap<String, i32>>,
) -> Result<Value, GenerationError> {
    validate_selection(service, request_version, profile, reference)?;
    let mut envelope = json!({
        "contract_version": version,
        "selection": {"astrology_profile": profile, "reference_version_id": reference},
        "request": input
    });
    if let Some(house) = house {
        envelope["house_system"] = json!(house);
    }
    if let Some(offsets) = offsets {
        envelope["offsets"] = json!(offsets);
    }
    Ok(envelope)
}

fn invalid() -> GenerationError {
    horoscope_error("HOROSCOPE_CALCULATION_FAILED")
}

fn array(value: &Value) -> Result<&Vec<Value>, GenerationError> {
    value.as_array().ok_or_else(invalid)
}

fn string(value: &Value) -> Result<&str, GenerationError> {
    value.as_str().ok_or_else(invalid)
}

fn unique_index<'a>(
    items: &'a [Value],
    field: &str,
) -> Result<HashMap<&'a str, &'a Value>, GenerationError> {
    let mut index = HashMap::new();
    for item in items {
        if index.insert(string(&item[field])?, item).is_some() {
            return Err(invalid());
        }
    }
    Ok(index)
}

/// Validate the complete facts and the reading projection before invoking a writer.
pub fn validate_horoscope_calculation(
    service: &str,
    public: &Value,
    calculation: &Value,
    period: bool,
) -> Result<Value, GenerationError> {
    let expected = if period {
        let request = validate_period_public_request_for_service(service, public)?;
        build_period_calculation_request_for_service(service, &request)?
    } else {
        let request = validate_public_request_for_service(service, public)?;
        build_calculation_request_for_service(service, &request)?
    };
    let version = if period {
        "horoscope_period_calculation_response_v2"
    } else {
        "horoscope_calculation_response_v2"
    };
    if calculation["contract_version"] != version {
        return Err(invalid());
    }
    let facts = &calculation["facts"];
    if facts["astrology_profile"] != public["astrology_profile"]
        || facts["reference_version_id"] != public["reference_version_id"]
        || !facts["profile_id"].as_i64().is_some_and(|id| id > 0)
    {
        return Err(invalid());
    }
    let projection = &calculation["projection"];
    let input = &expected["request"];
    if projection["service_code"] != service
        || projection["contract_version"]
            != input["contract_version"].as_str().map_or("", |v| {
                if period {
                    "horoscope_period_calculation_response"
                } else if v == "horoscope_calculation_request" {
                    "horoscope_calculation_response"
                } else {
                    ""
                }
            })
    {
        return Err(invalid());
    }
    if period {
        if !same_period_resolution(
            &projection["period_resolution"],
            &input["period_resolution"],
        ) || !same_scan_plan(&projection["scan_plan"], &input["scan_plan"])?
        {
            return Err(invalid());
        }
    } else if projection["period"] != input["period"] {
        return Err(invalid());
    }
    let field = if period { "snapshots" } else { "slots" };
    let key = if period { "snapshot_key" } else { "slot_code" };
    let expected_items = if period {
        &input["scan_plan"]["snapshots"]
    } else {
        &input["slots"]
    };
    let expected_index = unique_index(array(expected_items)?, key)?;
    let projected = unique_index(array(&projection[field])?, key)?;
    if expected_index.len() != projected.len() {
        return Err(invalid());
    }
    let days = facts["days"].as_object().ok_or_else(invalid)?;
    let mut fact_index = HashMap::new();
    for (date, instants) in days {
        for (utc, entries) in instants.as_object().ok_or_else(invalid)? {
            for (slot, fact) in entries.as_object().ok_or_else(invalid)? {
                if string(&fact["date"])? != date
                    || !same_time(string(&fact["instant_utc"])?, utc)
                    || string(&fact["key"])? != slot
                    || fact_index.insert(slot.as_str(), fact).is_some()
                {
                    return Err(invalid());
                }
            }
        }
    }
    if fact_index.len() != expected_index.len() {
        return Err(invalid());
    }
    for (key, expected_slot) in expected_index {
        let slot = projected.get(key).ok_or_else(invalid)?;
        let fact = fact_index.get(key).ok_or_else(invalid)?;
        validate_slot_identity(expected_slot, slot, fact, period, input, &expected)?;
        validate_slot_links(fact, slot, facts)?;
        if !period && public["location"].is_object() {
            let local = &fact["local_chart"];
            if local["latitude"].as_f64() != public["location"]["latitude"].as_f64()
                || local["longitude"].as_f64() != public["location"]["longitude"].as_f64()
                || local["house_system_code"] != public["house_system"]
            {
                return Err(invalid());
            }
        }
    }
    validate_evidence_index(projection, field)?;
    Ok(canonical_projection(projection, field))
}

fn same_period_resolution(left: &Value, right: &Value) -> bool {
    let normalize = |value: &Value| {
        let mut value = value.clone();
        if let Some(dates) = value["included_dates"].as_array_mut() {
            dates.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
        }
        value
    };
    normalize(left) == normalize(right)
}

fn canonical_projection(projection: &Value, field: &str) -> Value {
    let mut result = projection.clone();
    if let Some(slots) = result[field].as_array_mut() {
        slots.sort_by(|a, b| {
            a["reference_datetime_utc"]
                .as_str()
                .cmp(&b["reference_datetime_utc"].as_str())
        });
        for slot in slots {
            if let Some(transits) = slot["transits_to_natal"].as_array_mut() {
                transits
                    .sort_by(|a, b| a["evidence_key"].as_str().cmp(&b["evidence_key"].as_str()));
            }
        }
    }
    if let Some(snapshots) = result
        .get_mut("scan_plan")
        .and_then(|plan| plan.get_mut("snapshots"))
        .and_then(Value::as_array_mut)
    {
        snapshots.sort_by(|a, b| {
            a["reference_datetime_utc"]
                .as_str()
                .cmp(&b["reference_datetime_utc"].as_str())
        });
    }
    if let Some(dates) = result
        .get_mut("period_resolution")
        .and_then(|period| period.get_mut("included_dates"))
        .and_then(Value::as_array_mut)
    {
        dates.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
    }
    if let Some(keys) = result["evidence_keys"].as_array_mut() {
        keys.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
    }
    result
}

fn validate_evidence_index(projection: &Value, field: &str) -> Result<(), GenerationError> {
    let mut keys = HashSet::new();
    for slot in array(&projection[field])? {
        for transit in array(&slot["transits_to_natal"])? {
            if !keys.insert(string(&transit["evidence_key"])?) {
                return Err(invalid());
            }
        }
    }
    let mut indexed = HashSet::new();
    for key in array(&projection["evidence_keys"])? {
        if !indexed.insert(string(key)?) {
            return Err(invalid());
        }
    }
    if keys != indexed {
        return Err(invalid());
    }
    Ok(())
}

fn same_time(left: &str, right: &str) -> bool {
    let parse = |s: &str| {
        chrono::DateTime::parse_from_rfc3339(s)
            .ok()
            .map(|d| d.to_utc())
    };
    parse(left).is_some() && parse(left) == parse(right)
}

fn same_scan_plan(left: &Value, right: &Value) -> Result<bool, GenerationError> {
    let a = unique_index(array(&left["snapshots"])?, "snapshot_key")?;
    let b = unique_index(array(&right["snapshots"])?, "snapshot_key")?;
    Ok(left["scan_profile_code"] == right["scan_profile_code"]
        && left["granularity"] == right["granularity"]
        && left["snapshot_count"] == right["snapshot_count"]
        && a == b)
}

fn validate_slot_identity(
    expected: &Value,
    projected: &Value,
    fact: &Value,
    period: bool,
    input: &Value,
    envelope: &Value,
) -> Result<(), GenerationError> {
    let utc = string(&fact["instant_utc"])?;
    if period {
        if projected["date"] != expected["date"]
            || fact["date"] != expected["date"]
            || !same_time(string(&expected["reference_datetime_utc"])?, utc)
            || !same_time(string(&projected["reference_datetime_utc"])?, utc)
        {
            return Err(invalid());
        }
    } else {
        if projected["reference_local_time"] != expected["reference_local_time"]
            || !same_time(string(&projected["reference_datetime_utc"])?, utc)
            || fact["date"] != input["period"]["date"]
        {
            return Err(invalid());
        }
        let zone: Tz = string(&input["period"]["timezone"])?
            .parse()
            .map_err(|_| invalid())?;
        let instant = chrono::DateTime::parse_from_rfc3339(utc)
            .map_err(|_| invalid())?
            .with_timezone(&zone);
        let time =
            chrono::NaiveTime::parse_from_str(string(&expected["reference_local_time"])?, "%H:%M")
                .or_else(|_| {
                    chrono::NaiveTime::parse_from_str(
                        expected["reference_local_time"].as_str().unwrap_or(""),
                        "%H:%M:%S",
                    )
                })
                .map_err(|_| invalid())?;
        use chrono::{Offset, TimeZone};
        let offset = envelope["offsets"]
            .get(string(&expected["slot_code"])?)
            .and_then(Value::as_i64);
        if instant.date_naive().to_string() != string(&input["period"]["date"])?
            || instant.time() != time
            || offset.is_some_and(|o| o != i64::from(instant.offset().fix().local_minus_utc()))
            || (zone
                .from_local_datetime(&instant.naive_local())
                .single()
                .is_none()
                && offset.is_none())
        {
            return Err(invalid());
        }
    }
    Ok(())
}

fn validate_slot_links(fact: &Value, slot: &Value, facts: &Value) -> Result<(), GenerationError> {
    let positions = positions_by_id(array(&fact["positions"])?)?;
    let targets = positions_by_id(array(&fact["natal_targets"])?)?;
    let mut expected = HashMap::new();
    for aspect in array(&fact["natal_transits"])? {
        let source = positions
            .get(&aspect["source_id"].as_i64().ok_or_else(invalid)?)
            .ok_or_else(invalid)?;
        let target = targets
            .get(&aspect["target_id"].as_i64().ok_or_else(invalid)?)
            .ok_or_else(invalid)?;
        validate_aspect(aspect, facts)?;
        let aspect_id = aspect["aspect_id"]
            .as_i64()
            .ok_or_else(invalid)?
            .to_string();
        let aspect_code = facts["aspect_codes"].get(&aspect_id).ok_or_else(invalid)?;
        let suffix = format!(
            ":{}:{}:{}",
            aspect["source_id"], aspect["aspect_id"], aspect["target_id"]
        );
        if expected
            .insert(suffix, (source, target, aspect, aspect_code))
            .is_some()
        {
            return Err(invalid());
        }
    }
    let transits = array(&slot["transits_to_natal"])?;
    if transits.len() != expected.len() {
        return Err(invalid());
    }
    let mut seen = HashSet::new();
    for transit in transits {
        let key = string(&transit["evidence_key"])?;
        let suffix = key.rsplitn(4, ':').collect::<Vec<_>>();
        if suffix.len() != 4 || !seen.insert(key) {
            return Err(invalid());
        }
        let suffix = format!(":{}:{}:{}", suffix[2], suffix[1], suffix[0]);
        let (source, target, aspect, code) = expected.remove(&suffix).ok_or_else(invalid)?;
        if transit["transiting_object"] != source["position"]["object_code"]
            || transit["natal_target"]
                != format!("natal_{}", string(&target["position"]["object_code"])?)
            || transit["natal_house"] != target["natal_house_number"]
            || transit["aspect"] != *code
            || transit["orb_deg"] != aspect["orb_deg"]
            || transit["fact_type"] != "transit_to_natal"
            || transit["source"] != "profiled_transit"
            || !evidence_time_matches(suffix_time(key), string(&fact["instant_utc"])?)
        {
            return Err(invalid());
        }
    }
    if slot.get("local_chart").unwrap_or(&Value::Null) != &fact["local_chart"] {
        return Err(invalid());
    }
    validate_sky_links(fact, slot, facts, &positions)?;
    Ok(())
}

fn validate_sky_links(
    fact: &Value,
    slot: &Value,
    facts: &Value,
    positions: &HashMap<i64, &Value>,
) -> Result<(), GenerationError> {
    let ordered_positions = array(&fact["positions"])?;
    let objects = ordered_positions
        .iter()
        .map(|p| p["position"]["object_code"].clone())
        .collect::<Vec<_>>();
    if !same_items(&slot["sky_snapshot"]["visible_objects"], &objects)?
        || slot["sky_snapshot"]["source"] != "profiled_transit"
        || !same_time(
            string(&slot["sky_snapshot"]["reference_datetime_utc"])?,
            string(&fact["instant_utc"])?,
        )
    {
        return Err(invalid());
    }
    let houses = ordered_positions
        .iter()
        .map(|p| json!({"object": p["position"]["object_code"], "house": p["natal_house_number"]}))
        .collect::<Vec<_>>();
    if !same_items(&slot["natal_house_activations"], &houses)? {
        return Err(invalid());
    }
    if let Some(moon) = ordered_positions
        .iter()
        .find(|p| p["position"]["object_code"] == "moon")
    {
        if slot["moon_context"]["moon_sign"] != moon["position"]["sign_code"]
            || slot["moon_context"]["natal_house"] != moon["natal_house_number"]
            || slot["moon_context"]["source"] != "profiled_transit"
        {
            return Err(invalid());
        }
    }
    let mut aspects = Vec::new();
    for aspect in array(&fact["sky_aspects"])? {
        validate_aspect(aspect, facts)?;
        let source = positions
            .get(&aspect["source_id"].as_i64().ok_or_else(invalid)?)
            .ok_or_else(invalid)?;
        let target = positions
            .get(&aspect["target_id"].as_i64().ok_or_else(invalid)?)
            .ok_or_else(invalid)?;
        let code = aspect["aspect_id"]
            .as_i64()
            .ok_or_else(invalid)?
            .to_string();
        aspects.push(json!({
            "source": source["position"]["object_code"], "target": target["position"]["object_code"],
            "aspect": facts["aspect_codes"].get(&code).ok_or_else(invalid)?, "orb_deg": aspect["orb_deg"]
        }));
    }
    if !same_items(&slot["current_sky_aspects"], &aspects)? {
        return Err(invalid());
    }
    for field in ["local_house_placements", "angle_activations"] {
        if let Some(projected) = slot.get(field) {
            if projected != &fact[field] {
                return Err(invalid());
            }
        }
    }
    Ok(())
}

fn same_items(value: &Value, expected: &[Value]) -> Result<bool, GenerationError> {
    let actual = array(value)?;
    let left = actual.iter().map(Value::to_string).collect::<HashSet<_>>();
    let right = expected
        .iter()
        .map(Value::to_string)
        .collect::<HashSet<_>>();
    Ok(left.len() == actual.len() && right.len() == expected.len() && left == right)
}

fn suffix_time(key: &str) -> &str {
    key.rsplitn(4, ':').last().unwrap_or("")
}

fn evidence_time_matches(key: &str, utc: &str) -> bool {
    if same_time(key, utc) {
        return true;
    }
    let parsed = chrono::NaiveDateTime::parse_from_str(key, "%Y-%m-%d %H:%M:%S%.f UTC")
        .ok()
        .map(|d| d.and_utc().to_rfc3339());
    parsed.is_some_and(|d| same_time(&d, utc))
}

fn positions_by_id(items: &[Value]) -> Result<HashMap<i64, &Value>, GenerationError> {
    let mut out = HashMap::new();
    for position in items {
        let id = position["position"]["chart_object_id"]
            .as_i64()
            .ok_or_else(invalid)?;
        if out.insert(id, position).is_some() {
            return Err(invalid());
        }
    }
    Ok(out)
}

fn validate_aspect(aspect: &Value, facts: &Value) -> Result<(), GenerationError> {
    let orb = aspect["orb_deg"].as_f64().ok_or_else(invalid)?;
    let limit = aspect["limit_deg"].as_f64().ok_or_else(invalid)?;
    if orb < 0.0
        || orb > limit
        || aspect["profile_id"] != facts["profile_id"]
        || aspect["reference_version_id"] != facts["reference_version_id"]
    {
        return Err(invalid());
    }
    Ok(())
}
