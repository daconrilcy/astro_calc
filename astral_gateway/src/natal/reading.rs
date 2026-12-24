use astral_contracts::NatalVariant;
use serde_json::{json, Value};

use super::NatalGatewayPolicy;
use crate::{contracts::NatalReadingRequestV3, error::GatewayError, ports::CalculationAccess};

pub(super) fn request(
    input: &NatalReadingRequestV3,
    calculation: &Value,
    policy: &NatalGatewayPolicy,
    _access: &CalculationAccess,
) -> Result<Value, GatewayError> {
    let audience = audience(input, policy)?;
    let (version, data) = match policy.variant {
        NatalVariant::Full => {
            let projection = &calculation["llm_payload"];
            if projection["contract_version"] != "llm_projection_natal_v1"
                || projection["projection_level"] != policy.projection_level()
            {
                return Err(GatewayError::invalid_upstream());
            }
            let mut payload = calculation["audit_payload"]["payload"].clone();
            let object = payload
                .as_object_mut()
                .ok_or_else(GatewayError::invalid_upstream)?;
            object.insert(
                "calculation_result".into(),
                calculation["calculation_result"].clone(),
            );
            object.insert("llm_payload".into(), projection.clone());
            if calculation["audit_payload"]["contract_version"] != "natal_structured_v14" {
                return Err(GatewayError::invalid_upstream());
            }
            ("natal_structured_v14", payload)
        }
        NatalVariant::Simplified => (
            "natal_simplified_structured_v1",
            simplified_data(calculation, policy)?,
        ),
    };
    let simplified = policy.variant == NatalVariant::Simplified;
    let chapters = if simplified {
        json!([{"code":"identity","title":"Identité","min_words":null,"max_words":null,
            "target_tokens":null,"required_fields":[]}])
    } else {
        json!([])
    };
    Ok(json!({
        "request_id": input.context.request_id,
        "idempotency_key": null,
        "product_context": {
            "product_code": "natal_prompter",
            "interpretation_profile_code": policy.interpretation_profile_code(),
            "user_language": input.context.target_language_code,
            "audience_level": audience
        },
        "astro_result": {"contract_version":version,"chart_type":"natal","data":data},
        "astrologer_profile": {
            "profile_id":null,"name":null,"tone":"warm","jargon_level":"beginner",
            "wording_style":"clear","preferred_domains":["identity","emotional_life",
                "relationships","career","growth_path"],
            "forbidden_wording":[],"custom_instructions":null
        },
        "engine":{"domain_count":1,"allow_fallback":true},
        "response_contract": {
            "output_schema_version":"natal_reading_v1",
            "generation_mode":if simplified { "single_pass" } else { "chapter_orchestrated" },
            "format":"structured_json","chapters":chapters,"global_max_tokens":null,
            "include_astro_sources":!simplified,"include_legal_disclaimer":true
        },
        "safety_policy":null
    }))
}

pub(super) fn audience(
    input: &NatalReadingRequestV3,
    policy: &NatalGatewayPolicy,
) -> Result<&'static str, GatewayError> {
    let audience = match input
        .context
        .audience_level
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "" | "general" => policy.default_audience_level(),
        "beginner" => "beginner",
        "intermediate" => "intermediate",
        "expert" => "expert",
        _ => return Err(GatewayError::bad_request("Unsupported audience level.")),
    };
    Ok(audience)
}

fn simplified_data(
    calculation: &Value,
    policy: &NatalGatewayPolicy,
) -> Result<Value, GatewayError> {
    let controls = &calculation["llm_payload"];
    if controls["profile_code"] != policy.interpretation_profile_code() {
        return Err(GatewayError::invalid_upstream());
    }
    let allowed = controls["allowed_fact_codes"]
        .as_array()
        .ok_or_else(GatewayError::invalid_upstream)?;
    let blocked = controls["blocked_interpretation_fact_codes"]
        .as_array()
        .ok_or_else(GatewayError::invalid_upstream)?;
    let payload = &calculation["simplified_payload"]["payload"];
    let facts = payload["facts"]
        .as_array()
        .ok_or_else(GatewayError::invalid_upstream)?;
    let stable: Vec<_> = facts
        .iter()
        .filter(|fact| {
            let Some(object) = fact["object_code"].as_str() else {
                return false;
            };
            let code = json!(format!("{object}.sign"));
            let reliability = fact["reliability"].as_str().unwrap_or_default();
            matches!(
                reliability,
                "calculated_from_declared_datetime" | "stable_across_uncertainty_window"
            ) && allowed.contains(&code)
                && !blocked.contains(&code)
        })
        .cloned()
        .collect();
    let planets: serde_json::Map<String, Value> = stable
        .iter()
        .filter_map(|fact| {
            Some((
                fact["object_code"].as_str()?.to_owned(),
                json!({"sign": fact["sign_code"]}),
            ))
        })
        .collect();
    Ok(json!({
        "payload_contract":"natal_simplified_structured_v1",
        "computed_scope":calculation["computed_scope"],
        "input_precision_level":payload["input_precision_level"],
        "facts":stable,
        "planets":planets,
        "ambiguous_facts":[],
        "excluded_features":payload["excluded_features"],
        "llm_controls":controls
    }))
}
