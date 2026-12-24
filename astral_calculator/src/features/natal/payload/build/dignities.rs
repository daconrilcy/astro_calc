//! Module astral_calculator\src\features\natal\payload\build\dignities.rs du moteur astral_calculator.

use crate::domain::{BasicDignity, BasicSignal, ObjectPositionFact};
use crate::features::natal::catalog::BasicPayloadCatalog;
use crate::features::natal::dignities::{
    dignity_is_signal_worthy, essential_dignities_for_position, essential_dignities_for_positions,
};

pub(super) fn position_dignity_context(
    position: &ObjectPositionFact,
    catalog: &BasicPayloadCatalog,
) -> serde_json::Value {
    let dignities = essential_dignities_for_position(position, catalog);
    serde_json::Value::Array(
        dignities
            .into_iter()
            .map(|dignity| {
                serde_json::json!({
                    "fact_type": "essential_dignity",
                    "dignity_type": dignity.dignity_type,
                    "dignity_label": dignity.dignity_label,
                    "polarity": dignity.polarity,
                    "strength_score": dignity.strength_score,
                })
            })
            .collect(),
    )
}

pub(super) fn build_payload_dignities(
    positions: &[ObjectPositionFact],
    signals: &[BasicSignal],
    catalog: &BasicPayloadCatalog,
) -> Vec<BasicDignity> {
    essential_dignities_for_positions(positions, catalog)
        .into_iter()
        .map(|dignity| {
            let signal_key = dignity_signal_key(&dignity, catalog);
            let signal_key = signals
                .iter()
                .any(|signal| signal.signal_key == signal_key)
                .then_some(signal_key);

            BasicDignity {
                object_code: dignity.object_code,
                object_name: dignity.object_name,
                sign_id: dignity.sign_id,
                sign_code: dignity.sign_code,
                sign_name: dignity.sign_name,
                dignity_type: dignity.dignity_type,
                dignity_label: dignity.dignity_label,
                polarity: dignity.polarity,
                strength_score: dignity.strength_score,
                signal_key,
            }
        })
        .collect()
}

/// Fonction dignity_signal_key.
fn dignity_signal_key(
    dignity: &crate::features::natal::dignities::EssentialDignityFact,
    catalog: &BasicPayloadCatalog,
) -> String {
    if dignity_is_signal_worthy(dignity, catalog) {
        format!(
            "dignity:{}:{}:{}",
            dignity.object_code, dignity.dignity_type, dignity.sign_code
        )
    } else {
        String::new()
    }
}

use crate::domain::{
    AccidentalDignityConditionReference, CalculationProfileSnapshot, GeometricDignity,
    GeometricDignityRule, GeometricDignitySource, GeometricScoreBreakdown,
    ObjectSectAffinityReference,
};
use crate::shared::error::RuntimeError;
use std::collections::{BTreeMap, HashSet};

fn invalid_dignity() -> RuntimeError {
    RuntimeError::InvalidRuntimeTable("invalid geometric dignity references".into())
}

fn is_profile_body(id: i32, profile: &CalculationProfileSnapshot) -> bool {
    use crate::domain::ProfileBodyClass;
    matches!(
        profile.profile.body_types.get(&id),
        Some(
            ProfileBodyClass::Luminary
                | ProfileBodyClass::PersonalPlanet
                | ProfileBodyClass::SocialPlanet
                | ProfileBodyClass::TranspersonalPlanet
        )
    )
}

fn same_references<T: PartialEq>(provided: &[T], published: &[T], key: fn(&T) -> &str) -> bool {
    let by_key: std::collections::HashMap<_, _> = published.iter().map(|r| (key(r), r)).collect();
    let mut seen = HashSet::new();
    provided.len() == published.len()
        && by_key.len() == published.len()
        && provided
            .iter()
            .all(|r| seen.insert(key(r)) && by_key.get(key(r)) == Some(&r))
}

fn published_catalog(
    profile: &CalculationProfileSnapshot,
    catalog: &BasicPayloadCatalog,
    conditions: &[AccidentalDignityConditionReference],
    affinities: &[ObjectSectAffinityReference],
) -> Result<BasicPayloadCatalog, RuntimeError> {
    if !same_references(conditions, &profile.accidental_conditions, |r| {
        &r.condition_code
    }) || !same_references(affinities, &profile.sect_affinities, |r| &r.object_code)
        || !same_references(
            &catalog.accidental_triggers,
            &profile.accidental_triggers,
            |r| &r.condition_code,
        )
        || conditions.is_empty()
        || affinities.is_empty()
    {
        return Err(invalid_dignity());
    }
    // Rebuild the lookup tables from the verified published triggers.
    Ok(BasicPayloadCatalog::build(
        catalog.product_scoring.clone(),
        catalog.essential_dignity_rules.clone(),
        profile.accidental_triggers.clone(),
        catalog.accidental_scoring.clone(),
        catalog.accidental_polarity_bands.clone(),
        catalog.projection_reason_definitions.clone(),
        catalog.projection_label_definitions.clone(),
    ))
}

/// Dignités essentielles indépendantes du lieu.
pub(super) fn geometric_essential_dignities(
    positions: &[ObjectPositionFact],
    profile: &CalculationProfileSnapshot,
    catalog: &BasicPayloadCatalog,
    conditions: &[AccidentalDignityConditionReference],
    affinities: &[ObjectSectAffinityReference],
) -> Result<Vec<GeometricDignity>, RuntimeError> {
    validated_essential_dignities(positions, profile, catalog, conditions, affinities)
        .map(|(_, essential)| essential)
}

fn validated_essential_dignities(
    positions: &[ObjectPositionFact],
    profile: &CalculationProfileSnapshot,
    catalog: &BasicPayloadCatalog,
    conditions: &[AccidentalDignityConditionReference],
    affinities: &[ObjectSectAffinityReference],
) -> Result<(BasicPayloadCatalog, Vec<GeometricDignity>), RuntimeError> {
    let published_catalog = published_catalog(profile, catalog, conditions, affinities)?;
    let catalog = &published_catalog;
    let condition_codes: HashSet<_> = conditions
        .iter()
        .map(|c| c.condition_code.as_str())
        .collect();
    let affinity_codes: HashSet<_> = affinities.iter().map(|a| a.object_code.as_str()).collect();
    let trigger_codes: HashSet<_> = catalog
        .accidental_triggers
        .iter()
        .map(|trigger| trigger.condition_code.as_str())
        .collect();
    let classical_codes: HashSet<_> = catalog
        .essential_dignity_rules
        .iter()
        .map(|rule| rule.object_code.as_str())
        .collect();
    if trigger_codes != condition_codes
        || affinity_codes != classical_codes
        || condition_codes.len() != conditions.len()
        || condition_codes.len() != catalog.accidental_triggers.len()
        || affinity_codes.len() != affinities.len()
        || affinities.len()
            != profile
                .profile
                .body_types
                .values()
                .filter(|class| {
                    matches!(
                        class,
                        crate::domain::ProfileBodyClass::Luminary
                            | crate::domain::ProfileBodyClass::PersonalPlanet
                            | crate::domain::ProfileBodyClass::SocialPlanet
                    )
                })
                .count()
        || catalog
            .accidental_triggers
            .iter()
            .any(|t| !condition_codes.contains(t.condition_code.as_str()))
    {
        return Err(invalid_dignity());
    }
    let weights = &profile.profile.score_parameters.essential_weights;
    let mut by_code = BTreeMap::new();
    for weight in weights {
        if weight.score_profile_id != profile.profile.score_parameters.essential_score_profile_id {
            return Err(invalid_dignity());
        }
        if let Some(code) = weight.essential_type_code.as_deref() {
            if weight.essential_dignity_types_id.is_none() || by_code.insert(code, weight).is_some()
            {
                return Err(invalid_dignity());
            }
        }
    }
    let mut essential = Vec::new();
    for position in positions
        .iter()
        .filter(|p| is_profile_body(p.chart_object_id, profile))
    {
        let applicable = catalog
            .essential_dignity_rules
            .iter()
            .any(|rule| rule.object_code == position.object_code);
        let mut rules = Vec::new();
        for rule in catalog.essential_rules_for(&position.object_code, &position.sign_code) {
            let weight = by_code
                .get(rule.dignity_type.as_str())
                .ok_or_else(invalid_dignity)?;
            if rules
                .iter()
                .any(|r: &GeometricDignityRule| r.code == rule.dignity_type)
                || !weight.score_value.is_finite()
                || !weight.expression_weight.is_finite()
            {
                return Err(invalid_dignity());
            }
            rules.push(GeometricDignityRule {
                code: rule.dignity_type.clone(),
                strength: weight.expression_weight,
                source: GeometricDignitySource::Essential {
                    sign_id: position.sign_id,
                },
                score_delta: Some(weight.score_value),
                weight: Some((*weight).clone()),
            });
        }
        essential.push(GeometricDignity {
            object_id: position.chart_object_id,
            applicable,
            rules,
            score: None,
        });
    }
    Ok((published_catalog, essential))
}

/// Dignités essentielles et conditions accidentelles du thème local.
pub(super) fn geometric_dignities(
    positions: &[ObjectPositionFact],
    profile: &CalculationProfileSnapshot,
    catalog: &BasicPayloadCatalog,
    conditions: &[AccidentalDignityConditionReference],
    affinities: &[ObjectSectAffinityReference],
) -> Result<(Vec<GeometricDignity>, Vec<GeometricDignity>), RuntimeError> {
    let (published_catalog, essential) =
        validated_essential_dignities(positions, profile, catalog, conditions, affinities)?;
    let catalog = &published_catalog;
    let sun = positions
        .iter()
        .find(|p| p.object_code == "sun")
        .ok_or_else(invalid_dignity)?;
    let altitude = sun
        .altitude_deg
        .filter(|v| v.is_finite())
        .ok_or_else(invalid_dignity)?;
    let horizon = super::super::rules::chart_context::horizon_position_for_altitude(altitude);
    let sect = super::super::rules::chart_context::chart_sect_for_sun_horizon(horizon)
        .ok_or_else(invalid_dignity)?;
    let params = &profile.profile.score_parameters.accidental_parameters;
    if !params.overall_score_baseline.is_finite()
        || !params.overall_score_min.is_finite()
        || !params.overall_score_max.is_finite()
        || params.overall_score_min >= params.overall_score_max
        || !params.angle_proximity_max_orb_deg.is_finite()
    {
        return Err(invalid_dignity());
    }
    let mut selected_catalog = catalog.clone();
    selected_catalog.accidental_scoring.overall_score_baseline = params.overall_score_baseline;
    selected_catalog.accidental_scoring.overall_score_min = params.overall_score_min;
    selected_catalog.accidental_scoring.overall_score_max = params.overall_score_max;
    selected_catalog
        .accidental_scoring
        .angle_proximity_max_orb_deg = params.angle_proximity_max_orb_deg;
    let evaluated = super::accidental_dignities::build_accidental_dignities(
        positions,
        Some(sect),
        conditions,
        affinities,
        &HashSet::new(),
        &selected_catalog,
        "en",
    );
    let mut accidental = Vec::new();
    for evaluation in evaluated.evaluations {
        let position = positions
            .iter()
            .find(|p| p.object_code == evaluation.object_code)
            .ok_or_else(invalid_dignity)?;
        if !is_profile_body(position.chart_object_id, profile) {
            continue;
        }
        let mut rules = Vec::new();
        for condition in evaluation.conditions {
            let source = condition_source(&condition.source, position, positions)?;
            if !condition.score_delta.is_finite() || !condition.strength_score.is_finite() {
                return Err(invalid_dignity());
            }
            rules.push(GeometricDignityRule {
                code: condition.condition_code,
                strength: condition.strength_score,
                source,
                score_delta: Some(condition.score_delta),
                weight: None,
            });
        }
        let delta_sum = rules.iter().filter_map(|r| r.score_delta).sum::<f64>();
        let total = (params.overall_score_baseline + delta_sum)
            .clamp(params.overall_score_min, params.overall_score_max);
        accidental.push(GeometricDignity {
            object_id: position.chart_object_id,
            applicable: true,
            rules,
            score: Some(GeometricScoreBreakdown {
                baseline: params.overall_score_baseline,
                minimum: params.overall_score_min,
                maximum: params.overall_score_max,
                delta_sum,
                total,
            }),
        });
    }
    let expected = profile
        .profile
        .body_types
        .values()
        .filter(|class| {
            matches!(
                class,
                crate::domain::ProfileBodyClass::Luminary
                    | crate::domain::ProfileBodyClass::PersonalPlanet
                    | crate::domain::ProfileBodyClass::SocialPlanet
                    | crate::domain::ProfileBodyClass::TranspersonalPlanet
            )
        })
        .count();
    if accidental.len() != expected || accidental.iter().any(|d| d.rules.is_empty()) {
        return Err(invalid_dignity());
    }
    Ok((essential, accidental))
}

fn condition_source(
    source: &serde_json::Value,
    position: &ObjectPositionFact,
    positions: &[ObjectPositionFact],
) -> Result<GeometricDignitySource, RuntimeError> {
    let text = |key| {
        source
            .get(key)
            .and_then(|v| v.as_str())
            .map(str::to_owned)
            .ok_or_else(invalid_dignity)
    };
    if source.get("house_modality").is_some() {
        return Ok(GeometricDignitySource::HouseModality {
            house_number: position.house_number.ok_or_else(invalid_dignity)?,
            modality: text("house_modality")?,
        });
    }
    if source.get("angle_code").is_some() {
        let angle_code = text("angle_code")?;
        let angle = positions
            .iter()
            .find(|p| p.object_code == angle_code)
            .ok_or_else(invalid_dignity)?;
        let delta = (position.longitude_deg - angle.longitude_deg).rem_euclid(360.0);
        return Ok(GeometricDignitySource::AngleProximity {
            angle_code,
            angle_longitude_deg: angle.longitude_deg,
            object_longitude_deg: position.longitude_deg,
            orb_deg: delta.min(360.0 - delta),
        });
    }
    if source.get("motion_state").is_some() {
        return Ok(GeometricDignitySource::Motion {
            state: text("motion_state")?,
            state_id: position.motion_state_id,
        });
    }
    if source.get("horizon_position").is_some() {
        return Ok(GeometricDignitySource::Horizon {
            position: text("horizon_position")?,
            altitude_deg: position.altitude_deg,
        });
    }
    Ok(GeometricDignitySource::Sect {
        chart_sect: text("chart_sect")?,
        object_affinity: text("object_sect_affinity")?,
    })
}
