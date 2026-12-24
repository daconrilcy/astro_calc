use super::*;

pub fn validate_semantic_brief_references_only(value: &Value) -> Result<(), GenerationError> {
    let semantic = value.get("semantic_brief").ok_or_else(|| {
        period_v2_request_error(
            "HOROSCOPE_PERIOD_WRITER_REQUEST_INVALID",
            json!({ "missing": "semantic_brief" }),
        )
    })?;
    let included_dates = value["period_resolution"]["included_dates"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect::<HashSet<_>>();
    let snapshot_keys = value["scan_plan"]["snapshots"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|snapshot| snapshot["snapshot_key"].as_str())
        .collect::<HashSet<_>>();
    let evidence_items = value["evidence"].as_array().ok_or_else(|| {
        period_v2_request_error(
            "HOROSCOPE_PERIOD_EVIDENCE_MISSING",
            json!({ "field": "evidence" }),
        )
    })?;
    let mut evidence_keys = HashSet::new();
    for item in evidence_items {
        let Some(key) = item["evidence_key"].as_str() else {
            return Err(period_v2_request_error(
                "HOROSCOPE_PERIOD_EVIDENCE_MISSING",
                json!({ "field": "evidence.evidence_key" }),
            ));
        };
        if !evidence_keys.insert(key) {
            return Err(period_v2_request_error(
                "HOROSCOPE_PERIOD_EVIDENCE_DUPLICATE",
                json!({ "evidence_key": key }),
            ));
        }
    }
    validate_daily_signal_evidence(value, evidence_items)?;
    validate_semantic_brief_references(
        semantic,
        "",
        &included_dates,
        &snapshot_keys,
        &evidence_keys,
    )
}
pub(crate) fn period_v2_request_error(message: &str, details: Value) -> GenerationError {
    GenerationError::with_details(GenerationErrorCode::InvalidInput, message, details)
}
pub(crate) fn validate_semantic_brief_references(
    value: &Value,
    field_name: &str,
    included_dates: &HashSet<&str>,
    snapshot_keys: &HashSet<&str>,
    evidence_keys: &HashSet<&str>,
) -> Result<(), GenerationError> {
    match value {
        Value::Object(object) => {
            for (key, child) in object {
                validate_semantic_brief_references(
                    child,
                    key,
                    included_dates,
                    snapshot_keys,
                    evidence_keys,
                )?;
            }
        }
        Value::Array(items) => {
            if matches!(field_name, "evidence_keys" | "source_snapshot_keys") {
                let mut seen = HashSet::new();
                for item in items {
                    let Some(raw) = item.as_str() else {
                        return Err(period_v2_request_error(
                            "HOROSCOPE_PERIOD_WRITER_REQUEST_V2_INVALID_REFERENCE",
                            json!({ "field": field_name }),
                        ));
                    };
                    if !seen.insert(raw) {
                        return Err(period_v2_request_error(
                            "HOROSCOPE_PERIOD_WRITER_REQUEST_V2_DUPLICATE_REFERENCE",
                            json!({ "field": field_name, "value": raw }),
                        ));
                    }
                    let allowed = if field_name == "evidence_keys" {
                        evidence_keys.contains(raw)
                    } else {
                        snapshot_keys.contains(raw)
                    };
                    if !allowed {
                        return Err(period_v2_request_error(
                            "HOROSCOPE_PERIOD_WRITER_REQUEST_V2_UNKNOWN_REFERENCE",
                            json!({ "field": field_name, "value": raw }),
                        ));
                    }
                }
            } else {
                for item in items {
                    validate_semantic_brief_references(
                        item,
                        field_name,
                        included_dates,
                        snapshot_keys,
                        evidence_keys,
                    )?;
                }
            }
        }
        Value::String(raw) if field_name == "date" => {
            if !included_dates.contains(raw.as_str()) {
                return Err(period_v2_request_error(
                    "HOROSCOPE_PERIOD_WRITER_REQUEST_V2_DATE_OUTSIDE_PERIOD",
                    json!({ "date": raw }),
                ));
            }
        }
        _ => {}
    }
    Ok(())
}

fn validate_daily_signal_evidence(
    value: &Value,
    evidence: &[Value],
) -> Result<(), GenerationError> {
    let dates = value["period_resolution"]["included_dates"].as_array();
    let days = value["semantic_brief"]["daily_signal_summary"].as_array();
    let invalid = || {
        period_v2_request_error(
            "HOROSCOPE_PERIOD_WRITER_REQUEST_V2_INVALID_DAILY_SIGNAL",
            json!({ "field": "semantic_brief.daily_signal_summary" }),
        )
    };
    let (Some(dates), Some(days)) = (dates, days) else {
        return Err(invalid());
    };
    if dates.len() != days.len() {
        return Err(invalid());
    }
    let profile = value["detail_profile_code"].as_str().ok_or_else(invalid)?;
    if evidence.len() > period_detail_profile(profile)?.max_evidence {
        return Err(invalid());
    }
    for (date, day) in dates.iter().zip(days) {
        if day["date"] != *date {
            return Err(invalid());
        }
        let keys = day["evidence_keys"].as_array().ok_or_else(invalid)?;
        let available: Vec<_> = evidence
            .iter()
            .filter(|item| item["date"] == *date)
            .collect();
        if keys.is_empty() != available.is_empty() {
            return Err(invalid());
        }
        let referenced: Vec<_> = keys
            .iter()
            .map(|key| {
                available
                    .iter()
                    .copied()
                    .find(|item| item["evidence_key"] == *key)
                    .ok_or_else(invalid)
            })
            .collect::<Result<_, _>>()?;
        for (field, source) in [("theme_codes", "theme_code"), ("tone_codes", "tone_code")] {
            let codes = day[field].as_array().ok_or_else(invalid)?;
            if codes.is_empty() != referenced.is_empty()
                || codes
                    .iter()
                    .any(|code| !referenced.iter().any(|item| item[source] == *code))
            {
                return Err(invalid());
            }
        }
        if referenced.is_empty() != day["intensity"].is_null() {
            return Err(invalid());
        }
    }
    Ok(())
}

pub(crate) fn validate_free_period_key_dates(
    request: &Value,
    response: &Value,
) -> Result<(), GenerationError> {
    for day in response["key_days"].as_array().into_iter().flatten() {
        let date = day["date"]
            .as_str()
            .ok_or_else(|| horoscope_error("HOROSCOPE_PERIOD_EVIDENCE_MISSING"))?;
        let keys = day["evidence_keys"]
            .as_array()
            .ok_or_else(|| horoscope_error("HOROSCOPE_PERIOD_EVIDENCE_MISSING"))?;
        if keys.is_empty()
            || keys.iter().any(|key| {
                !request["evidence"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|item| item["date"] == date && item["evidence_key"] == *key)
            })
        {
            return Err(quality_error(
                "HOROSCOPE_PERIOD_EVIDENCE_MISSING",
                json!({ "date": date }),
            ));
        }
    }
    Ok(())
}
