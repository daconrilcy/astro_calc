use super::*;
pub(crate) fn period_evidence_from_snapshots(
    snapshots: &[Value],
) -> Result<Vec<Value>, GenerationError> {
    let mut out = Vec::new();
    let mut keys = HashSet::new();
    for snapshot in snapshots {
        let date = snapshot["date"]
            .as_str()
            .ok_or_else(|| horoscope_error("HOROSCOPE_PERIOD_CALCULATION_FAILED"))?;
        for fact in snapshot
            .get("transits_to_natal")
            .and_then(|value| value.as_array())
            .into_iter()
            .flatten()
        {
            let key = fact["evidence_key"]
                .as_str()
                .ok_or_else(|| horoscope_error("HOROSCOPE_PERIOD_EVIDENCE_MISSING"))?;
            if !keys.insert(key.to_string()) {
                return Err(horoscope_error("HOROSCOPE_PERIOD_EVIDENCE_MISSING"));
            }
            let fact_type = fact["fact_type"].as_str().unwrap_or("transit_active");
            let object = fact["transiting_object"].as_str().unwrap_or("moon");
            let aspect = fact.get("aspect").and_then(|value| value.as_str());
            if fact["source"] != "profiled_transit" {
                validate_legacy_period_orb(fact, aspect)?;
            }
            let theme = match object {
                "venus" => "relationship",
                "mars" => "energy",
                "mercury" => "communication",
                "jupiter" => "integration",
                "sun" => "clarity",
                _ => "organization",
            };
            let tone = period_internal_tone(theme, fact_type, aspect);
            let public_orb = if aspect.is_some() {
                fact.get("orb_deg").cloned().unwrap_or(Value::Null)
            } else {
                Value::Null
            };
            let natal_focus_code = period_natal_focus_code(fact);
            let natal_focus = period_natal_focus(&natal_focus_code);
            let human_label = format!(
                "{} met en avant le thème {} en touchant {}",
                period_object_public_label(object),
                period_theme_public_label(theme),
                natal_focus.label
            );
            out.push(json!({                "evidence_key": key,                "date": date,                "snapshot_key": snapshot["snapshot_key"].as_str().unwrap_or(""),                "fact_type": fact_type,                "source": fact["source"].as_str().unwrap_or("calculator"),                "transiting_object": object,                "natal_target": fact.get("natal_target").cloned().unwrap_or(Value::Null),                "aspect": fact.get("aspect").cloned().unwrap_or(Value::Null),                "orb_deg": public_orb,                "natal_house": fact.get("natal_house").cloned().unwrap_or(Value::Null),                "theme_code": theme,                "tone": tone,                "natal_focus_code": natal_focus_code,                "natal_focus_label": natal_focus.label,                "natal_focus_hint": natal_focus.hint,                "personalization_hint": natal_focus.hint,                "human_label": human_label            }));
        }
    }
    out.sort_by(|a, b| {
        a["date"]
            .as_str()
            .cmp(&b["date"].as_str())
            .then_with(|| a["snapshot_key"].as_str().cmp(&b["snapshot_key"].as_str()))
            .then_with(|| a["evidence_key"].as_str().cmp(&b["evidence_key"].as_str()))
    });
    Ok(out)
}

fn validate_legacy_period_orb(fact: &Value, aspect: Option<&str>) -> Result<(), GenerationError> {
    if !matches!(
        aspect,
        Some("conjunction" | "sextile" | "square" | "trine" | "opposition")
    ) {
        return Ok(());
    }
    let bands: Value = serde_json::from_str(ORB_BANDS_JSON)
        .map_err(|_| horoscope_error("HOROSCOPE_PERIOD_CALCULATION_FAILED"))?;
    let limit = array_orb_limit(&bands)?;
    if fact["orb_deg"].as_f64().unwrap_or(f64::INFINITY) > limit {
        return Err(horoscope_error("HOROSCOPE_PERIOD_CALCULATION_FAILED"));
    }
    Ok(())
}

fn array_orb_limit(bands: &Value) -> Result<f64, GenerationError> {
    bands["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| row["max_orb_deg"].as_f64())
        .filter(|orb| orb.is_finite() && *orb > 0.0)
        .max_by(f64::total_cmp)
        .ok_or_else(|| horoscope_error("HOROSCOPE_PERIOD_CALCULATION_FAILED"))
}

pub(crate) fn select_period_evidence(evidence: Vec<Value>, limit: usize) -> Vec<Value> {
    let mut days = std::collections::BTreeMap::<String, Vec<Value>>::new();
    for item in evidence {
        let date = item["date"].as_str().unwrap_or("").to_string();
        days.entry(date).or_default().push(item);
    }
    for items in days.values_mut() {
        items.sort_by(|a, b| {
            a["orb_deg"]
                .as_f64()
                .unwrap_or(f64::INFINITY)
                .total_cmp(&b["orb_deg"].as_f64().unwrap_or(f64::INFINITY))
                .then_with(|| a["evidence_key"].as_str().cmp(&b["evidence_key"].as_str()))
        });
    }
    let mut selected = Vec::new();
    let mut depth = 0;
    while selected.len() < limit {
        let mut added = false;
        for items in days.values() {
            if let Some(item) = items.get(depth) {
                selected.push(item.clone());
                added = true;
                if selected.len() == limit {
                    break;
                }
            }
        }
        if !added {
            break;
        }
        depth += 1;
    }
    selected
}
