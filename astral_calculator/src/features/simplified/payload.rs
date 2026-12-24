//! Module astral_calculator\src\features\simplified\payload.rs du moteur astral_calculator.

use serde_json::{json, Value};

use super::catalog::{ProfileFeatureExclusion, SimplifiedCatalog};
use super::facts::{CollectedSignFacts, RELIABILITY_DECLARED, RELIABILITY_STABLE};
use super::resolve::ResolvedSimplifiedInput;
use super::response::{
    AstroSimplifiedNatalResponse, InputPrecisionResponse, LimitationResponse, LlmPayloadControls,
    ReadingHintResponse, SimplifiedPayloadEnvelope, READING_COMPLETENESS_V1,
    RECOMMENDED_SIMPLIFIED_PROFILE_CODE, SIMPLIFIED_PAYLOAD_CONTRACT,
    SIMPLIFIED_RESPONSE_CONTRACT_VERSION,
};
use crate::domain::CalculatedChartFacts;

/// Fonction build_response.
pub fn build_response(
    resolved: &ResolvedSimplifiedInput,
    catalog: &SimplifiedCatalog,
    profile_feature_exclusions: &[ProfileFeatureExclusion],
    collected: CollectedSignFacts,
    angular_facts: Option<&CalculatedChartFacts>,
) -> AstroSimplifiedNatalResponse {
    let limitations: Vec<LimitationResponse> = resolved
        .limitations
        .iter()
        .filter_map(|code| catalog.limitation(code))
        .map(|entry| LimitationResponse {
            code: entry.code.clone(),
            severity: entry.severity.clone(),
            affects: SimplifiedCatalog::affected_features(entry),
        })
        .collect();

    let llm_controls =
        build_llm_controls(resolved, catalog, profile_feature_exclusions, &collected);

    AstroSimplifiedNatalResponse {
        response_contract_version: SIMPLIFIED_RESPONSE_CONTRACT_VERSION.to_string(),
        input_precision: InputPrecisionResponse {
            level: resolved.input_precision_level.clone(),
            date_provided: true,
            time_provided: resolved.birth_time.is_some(),
            timezone_provided: resolved.timezone.is_some(),
            location_provided: resolved.latitude.is_some(),
        },
        computed_scope: resolved.computed_scope.clone(),
        limitations,
        facts: collected.facts.clone(),
        ambiguous_facts: collected.ambiguous_facts.clone(),
        excluded_features: resolved.excluded_features.clone(),
        cusp_warnings: collected.cusp_warnings.clone(),
        simplified_payload: SimplifiedPayloadEnvelope {
            payload_contract: SIMPLIFIED_PAYLOAD_CONTRACT.to_string(),
            payload: build_simplified_payload(resolved, &collected, angular_facts),
        },
        llm_payload: llm_controls,
        reading_hint: ReadingHintResponse {
            recommended_profile_code: RECOMMENDED_SIMPLIFIED_PROFILE_CODE.to_string(),
            reading_completeness: READING_COMPLETENESS_V1.to_string(),
        },
    }
}

/// Fonction build_simplified_payload.
fn build_simplified_payload(
    resolved: &ResolvedSimplifiedInput,
    collected: &CollectedSignFacts,
    angular_facts: Option<&CalculatedChartFacts>,
) -> Value {
    let mut planets = json!({});
    if let Some(map) = planets.as_object_mut() {
        for fact in &collected.facts {
            if fact.reliability == RELIABILITY_STABLE || fact.reliability == RELIABILITY_DECLARED {
                map.insert(fact.object_code.clone(), json!({ "sign": fact.sign_code }));
            }
        }
    }

    let mut payload = json!({
        "payload_contract": SIMPLIFIED_PAYLOAD_CONTRACT,
        "computed_scope": resolved.computed_scope,
        "input_precision_level": resolved.input_precision_level,
        "facts": collected.facts,
        "ambiguous_facts": collected.ambiguous_facts,
        "excluded_features": resolved.excluded_features,
        "planets": planets,
    });

    if let Some(facts) = angular_facts {
        payload["position_count"] = json!(facts.positions.len());
        payload["house_cusp_count"] = json!(facts.house_cusps.len());
        payload["aspect_count"] = json!(facts.aspects.len());
    }

    payload
}

/// Fonction build_llm_controls.
fn build_llm_controls(
    resolved: &ResolvedSimplifiedInput,
    catalog: &SimplifiedCatalog,
    profile_feature_exclusions: &[ProfileFeatureExclusion],
    collected: &CollectedSignFacts,
) -> LlmPayloadControls {
    let allowed_fact_codes: Vec<String> = collected
        .facts
        .iter()
        .filter(|fact| catalog.allows_interpretive_affirmation(&fact.reliability))
        .map(|fact| format!("{}.sign", fact.object_code))
        .collect();

    let allowed_astro_basis_fact_ids: Vec<String> = collected
        .facts
        .iter()
        .filter(|fact| catalog.allows_interpretive_affirmation(&fact.reliability))
        .map(|fact| format!("placement:{}", fact.object_code))
        .collect();

    let blocked_interpretation_fact_codes: Vec<String> = collected
        .ambiguous_facts
        .iter()
        .map(|fact| format!("{}.sign", fact.object_code))
        .collect();

    let excluded_feature_codes = resolved.excluded_features.clone();
    let profile_excluded_feature_codes = SimplifiedCatalog::profile_feature_exclusions_for(
        profile_feature_exclusions,
        RECOMMENDED_SIMPLIFIED_PROFILE_CODE,
        &resolved.computed_scope,
    );

    let mut allowed_limitation_mentions = blocked_interpretation_fact_codes.clone();
    for feature in &excluded_feature_codes {
        push_unique(&mut allowed_limitation_mentions, feature);
    }
    for feature in &profile_excluded_feature_codes {
        push_unique(&mut allowed_limitation_mentions, feature);
    }
    for code in &resolved.limitations {
        push_unique(&mut allowed_limitation_mentions, code);
        if let Some(entry) = catalog.limitation(code) {
            for feature in SimplifiedCatalog::affected_features(entry) {
                push_unique(&mut allowed_limitation_mentions, &feature);
            }
        }
    }

    let mut forbidden_interpretation_topics = blocked_interpretation_fact_codes.clone();
    forbidden_interpretation_topics.extend(excluded_feature_codes.clone());
    forbidden_interpretation_topics.extend(profile_excluded_feature_codes.clone());
    forbidden_interpretation_topics.sort();
    forbidden_interpretation_topics.dedup();
    let forbidden_mirror = forbidden_interpretation_topics.clone();

    LlmPayloadControls {
        profile_code: RECOMMENDED_SIMPLIFIED_PROFILE_CODE.to_string(),
        allowed_fact_codes,
        allowed_astro_basis_fact_ids,
        blocked_interpretation_fact_codes,
        excluded_feature_codes,
        profile_excluded_feature_codes,
        allowed_limitation_mentions,
        forbidden_interpretation_topics: Some(forbidden_interpretation_topics),
        forbidden_topics: Some(forbidden_mirror),
    }
}

/// Fonction push_unique.
fn push_unique(out: &mut Vec<String>, value: &str) {
    if !out.iter().any(|existing| existing == value) {
        out.push(value.to_string());
    }
}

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
