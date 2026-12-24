//! Module astral_calculator\src\features\simplified\payload.rs du moteur astral_calculator.

use serde_json::{json, Value};

use super::catalog::{ProfileFeatureExclusion, SimplifiedCatalog};
use super::facts::CollectedSignFacts;

use super::response::{LlmPayloadControls, SimplifiedPayloadEnvelope, SIMPLIFIED_PAYLOAD_CONTRACT};

/// Selects interpretive sign facts without changing the calculated facts.
pub(super) fn candidate_controls(
    catalog: &SimplifiedCatalog,
    exclusions: &[ProfileFeatureExclusion],
    profile_code: &str,
    scope: &str,
    collected: &CollectedSignFacts,
) -> Result<LlmPayloadControls, crate::shared::error::RuntimeError> {
    let scope_definition = catalog.scope(scope).ok_or_else(|| {
        crate::shared::error::RuntimeError::InvalidRuntimeTable("missing simplified scope".into())
    })?;
    let profile_excluded =
        SimplifiedCatalog::profile_feature_exclusions_for(exclusions, profile_code, scope);
    if profile_excluded.is_empty() {
        return Err(crate::shared::error::RuntimeError::InvalidRuntimeTable(
            "missing simplified profile exclusions".into(),
        ));
    }
    let excluded = if !scope_definition.supports_angles || !scope_definition.supports_houses {
        let limitation = catalog
            .limitation("location_missing_for_ascendant_and_houses")
            .ok_or_else(|| {
                crate::shared::error::RuntimeError::InvalidRuntimeTable(
                    "missing location limitation".into(),
                )
            })?;
        SimplifiedCatalog::affected_features(limitation)
    } else {
        Vec::new()
    };
    let allowed: Vec<_> = collected
        .facts
        .iter()
        .filter(|fact| catalog.allows_interpretive_affirmation(&fact.reliability))
        .collect();
    let blocked: Vec<_> = collected
        .ambiguous_facts
        .iter()
        .map(|fact| format!("{}.sign", fact.object_code))
        .collect();
    let mut forbidden = blocked.clone();
    forbidden.extend(excluded.iter().cloned());
    forbidden.extend(profile_excluded.iter().cloned());
    forbidden.sort();
    forbidden.dedup();
    Ok(LlmPayloadControls {
        profile_code: profile_code.into(),
        allowed_fact_codes: allowed
            .iter()
            .map(|fact| format!("{}.sign", fact.object_code))
            .collect(),
        allowed_astro_basis_fact_ids: allowed
            .iter()
            .map(|fact| format!("placement:{}", fact.object_code))
            .collect(),
        blocked_interpretation_fact_codes: blocked,
        excluded_feature_codes: excluded,
        profile_excluded_feature_codes: profile_excluded,
        allowed_limitation_mentions: forbidden.clone(),
        forbidden_interpretation_topics: Some(forbidden.clone()),
        forbidden_topics: Some(forbidden),
    })
}

pub(super) fn candidate_payload(
    scope: &str,
    input_precision_level: &str,
    collected: &CollectedSignFacts,
    controls: &LlmPayloadControls,
) -> SimplifiedPayloadEnvelope {
    let planets: serde_json::Map<String, Value> = collected
        .facts
        .iter()
        .filter(|fact| {
            controls
                .allowed_fact_codes
                .contains(&format!("{}.sign", fact.object_code))
        })
        .map(|fact| (fact.object_code.clone(), json!({"sign": fact.sign_code})))
        .collect();
    SimplifiedPayloadEnvelope {
        payload_contract: SIMPLIFIED_PAYLOAD_CONTRACT.into(),
        payload: json!({
            "payload_contract": SIMPLIFIED_PAYLOAD_CONTRACT, "computed_scope": scope,
            "input_precision_level": input_precision_level,
            "facts": collected.facts, "ambiguous_facts": collected.ambiguous_facts,
            "excluded_features": controls.excluded_feature_codes, "planets": planets,
        }),
    }
}
