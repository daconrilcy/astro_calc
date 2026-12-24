use std::sync::OnceLock;

use astral_contracts::natal::{
    FACTS_SCHEMA, FULL_SCHEMA, PROJECTION_SCHEMA, SIMPLE_SCHEMA, STRUCTURED_SCHEMA,
};
use astral_contracts::{AstrologyProfile, CivilPrecision, NatalVariant};
use jsonschema::JSONSchema;
use serde_json::{json, Value};

use super::NatalGatewayPolicy;
use crate::{
    contracts::NatalReadingRequestV3,
    error::GatewayError,
    ports::{CalculationAccess, CalculatorPort},
};

const FULL: &str = "astro_engine_response_v2";
const SIMPLIFIED: &str = "astro_simplified_natal_response_v2";

pub(super) async fn calculate(
    port: &dyn CalculatorPort,
    policy: &NatalGatewayPolicy,
    request: &NatalReadingRequestV3,
    access: &CalculationAccess,
) -> Result<Value, GatewayError> {
    let envelope = envelope(policy, request)?;
    let result = match policy.variant {
        NatalVariant::Full => port.calculate_full_natal(&envelope, access).await?,
        NatalVariant::Simplified => port.calculate_simplified_natal(&envelope, access).await?,
    };
    if result["contract_version"] == "calculation_progress_v1" {
        if matches!(request.birth.precision, CivilPrecision::Exact { .. }) {
            return Err(GatewayError::invalid_upstream());
        }
        validate_progress(&result, policy)?;
        return Ok(result);
    }
    let simplified = policy.variant == NatalVariant::Simplified;
    if !valid_schema(&result, simplified) {
        return Err(GatewayError::invalid_upstream());
    }
    if result["status"] == "complete" {
        let request = request.clone();
        let policy = *policy;
        return tokio::task::spawn_blocking(move || {
            validate_identity(&result, &request, &policy)?;
            Ok(result)
        })
        .await
        .map_err(|_| GatewayError::invalid_upstream())?;
    }
    validate_identity(&result, request, policy)?;
    Ok(result)
}

fn envelope(
    policy: &NatalGatewayPolicy,
    request: &NatalReadingRequestV3,
) -> Result<Value, GatewayError> {
    if request.request_contract_version != "natal_reading_request_v3" {
        return Err(GatewayError::BadRequest("INVALID_REQUEST_STRUCTURE".into()));
    }
    let location = request.birth.location.as_ref().map(|l| {
        json!({
            "latitude_deg": l.latitude, "longitude_deg": l.longitude
        })
    });
    let simplified = policy.variant == NatalVariant::Simplified;
    let mut envelope = json!({
        "request_contract_version": if simplified { "astro_simplified_natal_request_v2" } else { "astro_engine_request_v2" },
        "calculation_type": "natal",
        "request": {
            "subject_label": null,
            "selection": {
                "astrology_profile": request.astrology_profile,
                "reference_version_id": request.reference_version_id,
                "interpretation_profile_code": policy.interpretation_profile_code(),
                "predictive_profile_code": null
            },
            "input": {
                "date": request.birth.date, "precision": request.birth.precision,
                "systems": request.birth.systems, "location": location
            }
        },
        "projection_level": policy.projection_level(),
        "language_code": request.context.target_language_code
    });
    if let Some(label) = request
        .birth
        .location
        .as_ref()
        .and_then(|l| l.label.as_ref())
    {
        envelope["location_label"] = json!(label);
    }
    Ok(envelope)
}

fn validate_progress(value: &Value, policy: &NatalGatewayPolicy) -> Result<(), GatewayError> {
    let expected = if policy.variant == NatalVariant::Full {
        "/v1/internal/calculations/natal"
    } else {
        "/v1/internal/calculations/natal/simplified"
    };
    let cursor = value["cursor"].as_u64();
    let total = value["total"].as_u64();
    let instruction = &value["resume_instruction"];
    if value.as_object().is_none_or(|o| o.len() != 6)
        || value["status"] != "progress"
        || instruction.as_object().is_none_or(|o| o.len() != 5)
        || !matches!((cursor, total), (Some(c), Some(t)) if c < t)
        || value["resume"] != true
        || instruction["method"] != "POST"
        || instruction["path"] != expected
        || instruction["body"] != "unchanged"
        || instruction["resume_header_value"] != "true"
        || instruction["headers"]
            != json!([
                "idempotency-key",
                "x-window-resume-secret",
                "x-window-resume"
            ])
    {
        return Err(GatewayError::invalid_upstream());
    }
    Ok(())
}

pub(super) fn public_progress(value: Value, path: &str) -> Result<Value, GatewayError> {
    Ok(json!({
        "contract_version": "natal_calculation_progress_v1",
        "status": "progress",
        "cursor": value["cursor"],
        "total": value["total"],
        "resume": true,
        "resume_instruction": {
            "method": "POST", "path": path, "body": "unchanged",
            "headers": ["idempotency-key", "x-window-resume-secret", "x-window-resume"],
            "resume_header_value": "true"
        }
    }))
}

fn validate_identity(
    result: &Value,
    request: &NatalReadingRequestV3,
    policy: &NatalGatewayPolicy,
) -> Result<(), GatewayError> {
    let profile = match request.astrology_profile {
        AstrologyProfile::Traditional => "traditional",
        AstrologyProfile::Modern => "modern",
    };
    let window = result["status"] == "complete";
    let simplified = policy.variant == NatalVariant::Simplified;
    let version = if simplified { SIMPLIFIED } else { FULL };
    if result["response_contract_version"] != version
        || window == matches!(request.birth.precision, CivilPrecision::Exact { .. })
    {
        return Err(GatewayError::invalid_upstream());
    }
    if window {
        let data = &result["result"];
        let product = if simplified { "simplified" } else { "natal" };
        if data["versions"]["reference"] != request.reference_version_id
            || data["versions"]["product"] != product
            || data["facts"]["profile"][0] != profile
            || data["precision"]
                != serde_json::to_value(&request.birth.precision).unwrap_or(Value::Null)
            || !astral_contracts::natal::identity::matches_window(
                &request.birth.date,
                &request.birth.precision,
                data,
            )
        {
            return Err(GatewayError::invalid_upstream());
        }
        return Ok(());
    }
    let facts = if simplified {
        &result["facts"]["data"]
    } else {
        &result["facts"]
    };
    if simplified && request.birth.location.is_none() && result["facts"]["scope"] == "sky" {
        if facts["profile"][0] != profile
            || !astral_contracts::natal::identity::matches_sky(
                &request.birth.date,
                &request.birth.precision,
                facts,
            )
        {
            return Err(GatewayError::invalid_upstream());
        }
        return Ok(());
    }
    validate_exact_facts(facts, request)
}

fn validate_exact_facts(
    facts: &Value,
    request: &NatalReadingRequestV3,
) -> Result<(), GatewayError> {
    let profile = match request.astrology_profile {
        AstrologyProfile::Traditional => "traditional",
        AstrologyProfile::Modern => "modern",
    };
    let input = &facts["input"];
    let location = request
        .birth
        .location
        .as_ref()
        .ok_or_else(GatewayError::invalid_upstream)?;
    if facts["contract_version"] != "natal_facts_v1"
        || facts["precision"]["state"] != "exact"
        || facts["provenance"]["astrology_profile"] != profile
        || facts["dictionary"]["profile"]["reference_version_id"] != request.reference_version_id
        || input["civil_date"] != request.birth.date
        || input["latitude_deg"].as_f64() != Some(location.latitude)
        || input["longitude_deg"].as_f64() != Some(location.longitude)
    {
        return Err(GatewayError::invalid_upstream());
    }
    if let CivilPrecision::Exact {
        time,
        timezone,
        utc_offset_seconds,
    } = &request.birth.precision
    {
        let source_precision = &facts["provenance"]["civil_precision"];
        if source_precision["timezone"] != *timezone
            || !same_time(source_precision["time"].as_str(), time)
            || source_precision["utc_offset_seconds"] != json!(utc_offset_seconds)
            || input["timezone"] != *timezone
            || !same_time(input["civil_time"].as_str(), time)
            || utc_offset_seconds.is_some_and(|offset| input["utc_offset_seconds"] != offset)
            || facts["provenance"]["civil_precision"]["precision"] != "exact"
        {
            return Err(GatewayError::invalid_upstream());
        }
    }
    Ok(())
}

fn same_time(actual: Option<&str>, requested: &str) -> bool {
    fn normalized(time: &str) -> String {
        let (whole, fraction) = time.split_once('.').unwrap_or((time, ""));
        let whole = if whole.len() == 5 {
            format!("{whole}:00")
        } else {
            whole.to_owned()
        };
        format!("{whole}.{}", fraction.trim_end_matches('0'))
    }
    actual.is_some_and(|actual| normalized(actual) == normalized(requested))
}

fn valid_schema(value: &Value, simplified: bool) -> bool {
    static FULL_VALIDATOR: OnceLock<Option<JSONSchema>> = OnceLock::new();
    static SIMPLE_VALIDATOR: OnceLock<Option<JSONSchema>> = OnceLock::new();
    let validator = if simplified {
        SIMPLE_VALIDATOR.get_or_init(|| compile_schema(SIMPLE_SCHEMA))
    } else {
        FULL_VALIDATOR.get_or_init(|| compile_schema(FULL_SCHEMA))
    };
    validator
        .as_ref()
        .is_some_and(|schema| schema.is_valid(value))
}

fn compile_schema(root: &str) -> Option<JSONSchema> {
    let mut root: Value = serde_json::from_str(root).ok()?;
    let documents = [
        ("natal_facts_v1.schema.json", FACTS_SCHEMA),
        ("natal_structured_v14.schema.json", STRUCTURED_SCHEMA),
        ("llm_projection_natal_v1.schema.json", PROJECTION_SCHEMA),
    ];
    rewrite_external_refs(&mut root, None);
    for (name, raw) in documents {
        let mut document: Value = serde_json::from_str(raw).ok()?;
        let key = name.trim_end_matches(".schema.json");
        let object = document.as_object_mut()?;
        object.remove("$id");
        object.remove("$schema");
        rewrite_external_refs(&mut document, Some(key));
        root["$defs"][key] = document;
    }
    JSONSchema::options().compile(&root).ok()
}

fn rewrite_external_refs(value: &mut Value, prefix: Option<&str>) {
    match value {
        Value::Object(map) => {
            if let Some(reference) = map.get("$ref").and_then(Value::as_str) {
                let (file, fragment) = reference.split_once('#').unwrap_or((reference, ""));
                let replacement = if file.is_empty() {
                    prefix.map(|p| format!("#/$defs/{p}{fragment}"))
                } else {
                    Some(format!(
                        "#/$defs/{}{fragment}",
                        file.trim_end_matches(".schema.json")
                    ))
                };
                if let Some(replacement) = replacement {
                    map.insert("$ref".into(), json!(replacement));
                }
            }
            for child in map.values_mut() {
                rewrite_external_refs(child, prefix);
            }
        }
        Value::Array(items) => {
            for child in items {
                rewrite_external_refs(child, prefix);
            }
        }
        _ => {}
    }
}
