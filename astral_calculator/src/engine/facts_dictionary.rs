//! Dictionnaire des références nécessaires aux faits de calcul.

use super::facts::{invalid, key, FactDictionary, NatalFactsContext};
use crate::application::ports::StoredCandidateChart;
use crate::domain::{
    CalculationProfileSnapshot, GeometricEvidence, GeometricFactRef, ProfileBodyClass,
    ProfileEndpoint,
};
use crate::shared::error::RuntimeError;
use serde_json::{json, Value};

fn class_code(class: ProfileBodyClass) -> &'static str {
    match class {
        ProfileBodyClass::Any => "any",
        ProfileBodyClass::Planet => "planet",
        ProfileBodyClass::Luminary => "luminary",
        ProfileBodyClass::PersonalPlanet => "personal_planet",
        ProfileBodyClass::SocialPlanet => "social_planet",
        ProfileBodyClass::TranspersonalPlanet => "transpersonal_planet",
        ProfileBodyClass::Angle => "angle",
        ProfileBodyClass::Point => "point",
    }
}

fn endpoint(endpoint: &ProfileEndpoint) -> Value {
    json!({
        "body_type": class_code(endpoint.body_type),
        "chart_object_id": endpoint.chart_object_id,
        "astral_point_id": endpoint.astral_point_id,
        "angle_point_id": endpoint.angle_point_id
    })
}

fn thresholds(t: &crate::domain::ProfileThresholds) -> Value {
    json!({
        "exact_orb_deg": t.exact_orb_deg,
        "strong_ratio": t.strong_ratio,
        "moderate_ratio": t.moderate_ratio,
        "weak_ratio": t.weak_ratio
    })
}

fn profile_dictionary(profile: &CalculationProfileSnapshot) -> Value {
    let p = &profile.profile;
    let a = &p.score_parameters.accidental_parameters;
    json!({
        "id": p.id,
        "code": p.code,
        "reference_version_id": p.reference_version_id,
        "version": profile.version,
        "phase_exact_deg": p.phase_exact_deg,
        "station_deg_per_day": p.station_deg_per_day,
        "max_civil_window_seconds": p.max_civil_window_seconds,
        "intensity_thresholds": thresholds(&p.intensity_thresholds),
        "allow_natal_definition_fallback": p.allow_natal_definition_fallback,
        "essential_score_profile_id": p.score_parameters.essential_score_profile_id,
        "accidental_score_profile_id": p.score_parameters.accidental_score_profile_id,
        "dominance_score_profile_id": p.score_parameters.dominance_score_profile_id,
        "accidental_parameters": {
            "id": a.id, "code": a.code,
            "overall_score_baseline": a.overall_score_baseline,
            "overall_score_min": a.overall_score_min,
            "overall_score_max": a.overall_score_max,
            "angle_proximity_max_orb_deg": a.angle_proximity_max_orb_deg
        }
    })
}

pub(super) fn base_dictionary(
    chart: &StoredCandidateChart,
    profile: &CalculationProfileSnapshot,
    context: &NatalFactsContext<'_>,
) -> FactDictionary {
    let mut d = FactDictionary {
        profile: profile_dictionary(profile),
        systems: json!({
        "zodiacal_system": {"id": chart.input.zodiacal_reference_system_id, "name": context.zodiacal_system_label},
        "coordinate_system": {"id": chart.input.coordinate_reference_system_id, "name": context.coordinate_system_label},
        "house_system": {"id": context.house_system.id, "code": context.house_system.code,
            "name": context.house_system.name, "engine_code": context.house_system.calculation_engine_code}
        }),
        units: json!({
        "longitude_deg": "degree", "latitude_deg": "degree", "altitude_deg": "degree",
        "apparent_speed_deg_per_day": "degree_per_day", "orb_deg": "degree",
        "utc_offset_seconds": "second", "altitude_m": "metre",
        "jd_tt": "julian_day_tt", "jd_ut1": "julian_day_ut1"
        }),
        ..FactDictionary::default()
    };
    for object in context.objects {
        if let Some(class) = profile.profile.body_types.get(&object.id) {
            d.objects.insert(key(object.id), json!({
                "id": object.id, "code": object.code, "name": object.name,
                "body_class": class_code(*class), "swe_id": object.swe_id,
                "role_code": object.role_code, "role_label": object.role_label,
                "is_luminary": object.is_luminary, "is_planet_symbolic": object.is_planet_symbolic,
                "is_visible_to_naked_eye": object.is_visible_to_naked_eye,
                "position_priority_base": object.position_priority_base,
                "angle_priority_base": object.angle_priority_base, "source_weight": object.source_weight
            }));
        }
    }
    for sign in &context.references.signs {
        d.signs.insert(
            key(sign.id),
            json!({
                "id": sign.id, "code": sign.code, "name": sign.name,
                "element_code": sign.element_code, "modality_code": sign.modality_code,
                "polarity_code": sign.polarity_code
            }),
        );
    }
    for house in &context.references.houses {
        d.houses.insert(key(house.id), json!({
            "id": house.id, "number": house.number, "name": house.name,
            "theme_code": house.theme_code, "modality_code": house.modality_code,
            "modality_label": house.modality_label, "accidental_strength": house.accidental_strength,
            "modality_priority_delta": house.modality_priority_delta,
            "interpretation_weight": house.interpretation_weight
        }));
    }
    for angle in &context.references.angle_points {
        d.angles.insert(
            key(angle.id),
            json!({
                "id": angle.id, "code": angle.code, "short_label": angle.short_label,
                "full_name": angle.full_name, "axis": angle.axis,
                "opposite_angle_code": angle.opposite_angle_code,
                "associated_house": angle.associated_house,
                "chart_object_id": angle.chart_object_id
            }),
        );
    }
    for motion in &context.references.motion_states {
        d.motion_states.insert(
            key(motion.id),
            json!({
                "id": motion.id, "code": motion.code, "label": motion.label,
                "motion_family": motion.motion_family
            }),
        );
    }
    for horizon in &context.references.horizon_positions {
        d.horizon_positions.insert(
            key(horizon.id),
            json!({
                "id": horizon.id, "code": horizon.code, "label": horizon.label
            }),
        );
    }
    d
}

pub(super) fn aspect_dictionary(
    dictionary: &mut FactDictionary,
    chart: &StoredCandidateChart,
    profile: &CalculationProfileSnapshot,
) -> Result<(), RuntimeError> {
    for aspect in &chart.facts.aspects {
        let definition = profile
            .aspects
            .iter()
            .find(|a| a.aspect_id == aspect.aspect_id)
            .ok_or_else(invalid)?;
        dictionary.aspects.insert(
            key(aspect.aspect_id),
            json!({
                "id": definition.aspect_id, "definition_id": definition.definition_id,
                "code": definition.code, "name": aspect.aspect_name, "family": aspect.aspect_family,
                "target_angle_deg": definition.angle, "default_orb_deg": definition.default_orb_deg,
                "intensity_thresholds": thresholds(&definition.intensity_thresholds)
            }),
        );
        let resolution = crate::astrology::profile::resolve_orb(
            profile,
            crate::astrology::profile::ProfileContext::Natal,
            aspect.aspect_id,
            aspect.source_chart_object_id,
            aspect.target_chart_object_id,
        )?;
        for candidate in resolution.candidates {
            let rule = profile
                .rules
                .iter()
                .find(|r| r.id == candidate.rule_id)
                .ok_or_else(invalid)?;
            dictionary.orb_rules.insert(key(rule.id), json!({
                "id": rule.id, "aspect_id": rule.aspect_id,
                "context": rule.calculation_context, "source": endpoint(&rule.source),
                "target": endpoint(&rule.target), "limit_deg": rule.orb_deg, "priority": rule.priority
            }));
        }
    }
    Ok(())
}

pub(super) fn geometry_dictionary(
    dictionary: &mut FactDictionary,
    profile: &CalculationProfileSnapshot,
    evidence: &GeometricEvidence,
    context: &NatalFactsContext<'_>,
) -> Result<(), RuntimeError> {
    for score in &evidence.house_scores {
        for term in &score.terms {
            let weight = profile
                .profile
                .score_parameters
                .dominance_weights
                .iter()
                .find(|w| w.factor_code == term.factor_code)
                .ok_or_else(invalid)?;
            dictionary.score_factors.insert(
                weight.factor_code.clone(),
                json!({
                    "id": weight.factor_type_id, "score_profile_id": weight.score_profile_id,
                    "code": weight.factor_code, "weight": weight.weight,
                    "min_value": weight.min_value, "max_value": weight.max_value,
                    "normalization_method": weight.normalization_method
                }),
            );
        }
    }
    for dignity in &evidence.accidental_dignities {
        for rule in &dignity.rules {
            if let crate::domain::GeometricDignitySource::Sect {
                object_affinity, ..
            } = &rule.source
            {
                let object = context
                    .objects
                    .iter()
                    .find(|o| o.id == dignity.object_id)
                    .ok_or_else(invalid)?;
                let affinity = profile
                    .sect_affinities
                    .iter()
                    .find(|a| {
                        a.object_code == object.code && a.sect_affinity_code == *object_affinity
                    })
                    .ok_or_else(invalid)?;
                dictionary.sect_affinities.insert(
                    key(object.id),
                    json!({
                        "object_id": object.id, "code": affinity.sect_affinity_code,
                        "is_variable": affinity.is_variable, "description": affinity.description
                    }),
                );
            }
            let condition = profile
                .accidental_conditions
                .iter()
                .find(|c| c.condition_code == rule.code)
                .ok_or_else(invalid)?;
            dictionary.accidental_conditions.insert(rule.code.clone(), json!({
                "code": condition.condition_code, "family": condition.condition_family,
                "label": condition.label, "polarity": condition.polarity,
                "strength_score": condition.strength_score, "score_delta": condition.score_delta,
                "description": condition.description
            }));
        }
    }
    for dignity in &evidence.essential_dignities {
        let object = context
            .objects
            .iter()
            .find(|o| o.id == dignity.object_id)
            .ok_or_else(invalid)?;
        for rule in &dignity.rules {
            let crate::domain::GeometricDignitySource::Essential { sign_id } = rule.source else {
                return Err(invalid());
            };
            let sign = context
                .references
                .signs
                .iter()
                .find(|s| s.id == sign_id)
                .ok_or_else(invalid)?;
            let reference = context
                .essential_rules
                .iter()
                .find(|r| {
                    r.object_code == object.code
                        && r.sign_code == sign.code
                        && r.dignity_type == rule.code
                })
                .ok_or_else(invalid)?;
            dictionary.essential_rules.insert(
                format!("{}:{}:{}", object.id, sign_id, rule.code),
                json!({
                    "object_id": object.id, "sign_id": sign_id, "code": reference.dignity_type,
                    "label": reference.dignity_label, "polarity": reference.polarity,
                    "strength_score": reference.strength_score, "priority_delta": reference.priority_delta,
                    "signal_weight_delta": reference.signal_weight_delta,
                    "signal_worthy_min_strength": reference.signal_worthy_min_strength,
                    "emphasis_weight": reference.emphasis_weight, "weight": rule.weight
                }),
            );
        }
    }
    for domicile in &profile.domiciles {
        if dictionary.signs.contains_key(&key(domicile.sign_id))
            && dictionary
                .objects
                .contains_key(&key(domicile.chart_object_id))
        {
            dictionary.domiciles.insert(
                key(domicile.sign_id),
                json!({
                    "sign_id": domicile.sign_id, "object_id": domicile.chart_object_id,
                    "weight": domicile.weight, "profile_id": profile.profile.id
                }),
            );
        } else {
            return Err(invalid());
        }
    }
    let lunar = &evidence.lunar_phase;
    dictionary.lunar_phase = json!({
        "code": lunar.phase_code, "label": lunar.phase_label, "cycle_family": lunar.cycle_family,
        "range_deg": lunar.phase_angle_range_deg, "exact_anchor_deg": lunar.exact_phase_anchor_deg,
        "is_major": lunar.is_major_lunar_phase
    });
    Ok(())
}

pub(super) fn validate_dictionary(
    chart: &StoredCandidateChart,
    profile: &CalculationProfileSnapshot,
    evidence: &GeometricEvidence,
    dictionary: &FactDictionary,
) -> Result<(), RuntimeError> {
    if dictionary.objects.len() != profile.profile.body_types.len()
        || dictionary.signs.len() != profile.signs.len()
        || dictionary.houses.len() != chart.facts.house_cusps.len()
        || dictionary.angles.len() != profile.angle_objects.len()
        || dictionary.domiciles.len() != profile.signs.len()
    {
        return Err(invalid());
    }
    for position in &chart.facts.positions {
        if !dictionary
            .objects
            .contains_key(&key(position.chart_object_id))
            || !dictionary.signs.contains_key(&key(position.sign_id))
            || position
                .house_id
                .is_none_or(|id| !dictionary.houses.contains_key(&key(id)))
            || position
                .motion_state_id
                .is_some_and(|id| !dictionary.motion_states.contains_key(&key(id)))
            || position
                .horizon_position_id
                .is_some_and(|id| !dictionary.horizon_positions.contains_key(&key(id)))
        {
            return Err(invalid());
        }
    }
    validate_geometry_references(chart, profile, evidence)
}

fn validate_geometry_references(
    chart: &StoredCandidateChart,
    profile: &CalculationProfileSnapshot,
    evidence: &GeometricEvidence,
) -> Result<(), RuntimeError> {
    let position_exists = |id| {
        chart
            .facts
            .positions
            .iter()
            .any(|p| p.chart_object_id == id)
    };
    let sign_exists = |id| profile.signs.iter().any(|s| s.id == id);
    let house_exists = |number| {
        chart
            .facts
            .house_cusps
            .iter()
            .any(|c| c.house_number == number)
    };
    let resolves = |reference: &GeometricFactRef| match reference {
        GeometricFactRef::Position(id) => position_exists(*id),
        GeometricFactRef::HouseCusp(number) => house_exists(*number),
        GeometricFactRef::Domicile(id) => sign_exists(*id),
        GeometricFactRef::Aspect(a, b, id) => chart.facts.aspects.iter().any(|x| {
            x.aspect_id == *id
                && ((x.source_chart_object_id == *a && x.target_chart_object_id == *b)
                    || (x.source_chart_object_id == *b && x.target_chart_object_id == *a))
        }),
        GeometricFactRef::EssentialDignity(id, code) => {
            dignity_exists(&evidence.essential_dignities, *id, code)
        }
        GeometricFactRef::AccidentalDignity(id, code) => {
            dignity_exists(&evidence.accidental_dignities, *id, code)
        }
    };
    let invalid_scores = evidence.house_scores.iter().any(|score| {
        !house_exists(score.house_number)
            || score.terms.iter().any(|term| {
                !position_exists(term.object_id)
                    || term.references.iter().any(|reference| !resolves(reference))
            })
    });
    let invalid_chains = evidence.rulership_chains.iter().any(|chain| {
        !position_exists(chain.source_object_id)
            || chain.steps.iter().any(|step| {
                !position_exists(step.object_id)
                    || !position_exists(step.ruler_object_id)
                    || !sign_exists(step.sign_id)
            })
    });
    if invalid_scores || invalid_chains {
        return Err(invalid());
    }
    Ok(())
}

fn dignity_exists(dignities: &[crate::domain::GeometricDignity], id: i32, code: &str) -> bool {
    dignities
        .iter()
        .any(|d| d.object_id == id && d.rules.iter().any(|r| r.code == code))
}
