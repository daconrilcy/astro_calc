//! Module astral_calculator\src\features\natal\payload\build\mod.rs du moteur astral_calculator.

mod accidental_dignities;
/// Module angles.
mod angles;
/// Module chart_context.
mod chart_context;
/// Module dignities.
mod dignities;
/// Module emphasis.
mod emphasis;
/// Module house_axes.
mod house_axes;
/// Module json.
mod json;
/// Module lunar_phase.
mod lunar_phase;
mod projection_reasons;
/// Module reading_plan.
mod reading_plan;
/// Module rulership.
mod rulership;
/// Module signal_filters.
mod signal_filters;

use std::collections::{HashMap, HashSet};

use crate::domain::BasicPayloadCatalog;
use crate::domain::{
    AccidentalDignityConditionReference, BasicObjectPosition, BasicPayload, BasicSignal,
    HouseAxisReference, InterpretationSignalRow, LunarPhaseReference, NatalChartInput,
    ObjectPositionFact, ObjectSectAffinityReference,
};
use angles::{
    angle_object_codes_from_positions, build_payload_angles, structural_axis_pairs_from_positions,
};
use chart_context::{build_chart_context, visibility_context};
use dignities::{build_payload_dignities, position_dignity_context};
use emphasis::build_chart_emphasis;
use json::{
    payload_aspect_context, payload_f64, payload_string, payload_string_array, payload_value,
    position_house_context, position_house_modality, position_motion_context,
    position_object_context, position_sign_context,
};
use reading_plan::build_reading_plan;
use rulership::build_rulership_context;
use signal_filters::{is_angle_to_angle_aspect_signal, is_structural_axis_signal_for_pairs};

pub struct BasicPayloadBuilderInput<'a> {
    pub chart_calculation_id: i32,
    pub input: &'a NatalChartInput,
    pub positions: &'a [ObjectPositionFact],
    pub signals: &'a [InterpretationSignalRow],
    pub domicile_rulers: &'a [crate::domain::DomicileRulerReference],
    pub house_axes: &'a [HouseAxisReference],
    pub lunar_phases: &'a [LunarPhaseReference],
    pub accidental_conditions: &'a [AccidentalDignityConditionReference],
    pub sect_affinities: &'a [ObjectSectAffinityReference],
    pub catalog: &'a BasicPayloadCatalog,
    pub language_code: &'a str,
}

fn geometric_draft(
    scores: &[crate::domain::GeometricHouseScore],
    house: i32,
    theme: &str,
    positions: &[ObjectPositionFact],
    angles: &[crate::domain::BasicAngleFact],
) -> house_axes::HouseScoreDraft {
    use projection_reasons::{
        reason_angle_in_house, reason_object_in_house, reason_theme_emphasis,
    };
    let score = scores
        .iter()
        .find(|score| score.house_number == house)
        .map_or(0.0, |s| s.total);
    let mut reasons = Vec::new();
    for position in positions.iter().filter(|p| p.house_number == Some(house)) {
        reasons.push(
            if angles.iter().any(|a| a.angle_code == position.object_code) {
                reason_angle_in_house(&position.object_code, house, theme)
            } else {
                reason_object_in_house(&position.object_code, house, Some(theme))
            },
        );
    }
    if reasons.is_empty() {
        reasons.push(reason_theme_emphasis(theme));
    }
    house_axes::HouseScoreDraft {
        raw_score: score,
        reason_details: reasons,
        ..Default::default()
    }
}

/// Assemble les preuves intrinsèques d'un ciel sans lieu.
pub fn build_intrinsic_evidence(
    facts: &crate::domain::CalculatedChartFacts,
    profile: &crate::domain::CalculationProfileSnapshot,
    catalog: &BasicPayloadCatalog,
    conditions: &[AccidentalDignityConditionReference],
    affinities: &[ObjectSectAffinityReference],
    lunar_phases: &[LunarPhaseReference],
) -> Result<crate::domain::GeometricEvidence, crate::shared::error::RuntimeError> {
    let invalid = || {
        crate::shared::error::RuntimeError::InvalidRuntimeTable("invalid geocentric facts".into())
    };
    let ids: HashSet<_> = facts.positions.iter().map(|p| p.chart_object_id).collect();
    let expected: HashSet<_> = profile
        .profile
        .body_types
        .keys()
        .filter(|id| !profile.angle_objects.values().any(|angle| angle == *id))
        .copied()
        .collect();
    if ids != expected
        || ids.len() != facts.positions.len()
        || !facts.house_cusps.is_empty()
        || facts.positions.iter().any(|p| {
            p.house_id.is_some()
                || p.house_number.is_some()
                || p.altitude_deg.is_some()
                || p.horizon_position_id.is_some()
                || !p.matches_calculation_profile(profile)
        })
    {
        return Err(invalid());
    }
    crate::astrology::aspects::validate_natal_aspect_facts(
        &facts.positions,
        &facts.aspects,
        profile,
    )?;
    let chains = crate::astrology::rulership::rulership_graph(&facts.positions, profile)?;
    let essential = dignities::geometric_essential_dignities(
        &facts.positions,
        profile,
        catalog,
        conditions,
        affinities,
    )?;
    let lunar_phase =
        lunar_phase::build_lunar_phase_context(lunar_phases, &facts.positions, &[], &[], "en")
            .ok_or_else(invalid)?;
    Ok(crate::domain::GeometricEvidence {
        profile_code: profile.profile.code.clone(),
        reference_version: profile.version.clone(),
        convention: "geometric_house_factors_v1".into(),
        house_scores: Vec::new(),
        rulership_chains: chains,
        essential_dignities: essential,
        accidental_dignities: Vec::new(),
        lunar_phase,
    })
}

/// Assemble les preuves complètes avant sélection éditoriale.
pub fn build_geometric_evidence(
    facts: &crate::domain::CalculatedChartFacts,
    profile: &crate::domain::CalculationProfileSnapshot,
    catalog: &BasicPayloadCatalog,
    conditions: &[AccidentalDignityConditionReference],
    affinities: &[ObjectSectAffinityReference],
    lunar_phases: &[LunarPhaseReference],
) -> Result<crate::domain::GeometricEvidence, crate::shared::error::RuntimeError> {
    use crate::shared::error::RuntimeError;
    let invalid = || RuntimeError::InvalidRuntimeTable("invalid geometric facts".into());
    let rulers = crate::application::chart_context::validate_candidate_facts(facts, profile)?;
    let chains = crate::astrology::rulership::rulership_graph(&facts.positions, profile)?;
    let (essential, accidental) =
        dignities::geometric_dignities(&facts.positions, profile, catalog, conditions, affinities)?;
    let lunar_phase =
        lunar_phase::build_lunar_phase_context(lunar_phases, &facts.positions, &[], &[], "en")
            .ok_or_else(invalid)?;
    let house_scores = crate::domain::geometric_house_scores(
        facts,
        profile,
        &rulers
            .iter()
            .map(|r| (r.house_number, r.object_id))
            .collect::<Vec<_>>(),
        &accidental,
    )?;
    Ok(crate::domain::GeometricEvidence {
        profile_code: profile.profile.code.clone(),
        reference_version: profile.version.clone(),
        convention: "geometric_house_factors_v1".into(),
        house_scores,
        rulership_chains: chains,
        essential_dignities: essential,
        accidental_dignities: accidental,
        lunar_phase,
    })
}

/// Monte ensemble la projection éditoriale et ses preuves géométriques indépendantes.
pub fn build_candidate_payload(
    input: BasicPayloadBuilderInput<'_>,
    facts: &crate::domain::CalculatedChartFacts,
    profile: &crate::domain::CalculationProfileSnapshot,
) -> Result<(BasicPayload, crate::domain::GeometricEvidence), crate::shared::error::RuntimeError> {
    let evidence = build_geometric_evidence(
        facts,
        profile,
        input.catalog,
        input.accidental_conditions,
        input.sect_affinities,
        input.lunar_phases,
    )?;
    let input = BasicPayloadBuilderInput {
        positions: &facts.positions,
        ..input
    };
    let payload = build_payload_with_geometry_scores(
        input,
        &facts.house_cusps,
        profile,
        Some(&evidence.house_scores),
    )?;
    Ok((payload, evidence))
}

/// Fonction build_basic_payload.
pub fn build_basic_payload(
    chart_calculation_id: i32,
    input: &NatalChartInput,
    positions: &[ObjectPositionFact],
    signals: &[InterpretationSignalRow],
    catalog: &BasicPayloadCatalog,
    language_code: &str,
) -> BasicPayload {
    build_basic_payload_with_rulership(
        chart_calculation_id,
        input,
        positions,
        signals,
        &[],
        catalog,
        language_code,
    )
}

/// Fonction build_basic_payload_with_rulership.
pub fn build_basic_payload_with_rulership(
    chart_calculation_id: i32,
    input: &NatalChartInput,
    positions: &[ObjectPositionFact],
    signals: &[InterpretationSignalRow],
    domicile_rulers: &[crate::domain::DomicileRulerReference],
    catalog: &BasicPayloadCatalog,
    language_code: &str,
) -> BasicPayload {
    build_basic_payload_with_references(
        chart_calculation_id,
        input,
        positions,
        signals,
        domicile_rulers,
        &[],
        catalog,
        language_code,
    )
}

/// Fonction build_basic_payload_with_references.
pub fn build_basic_payload_with_references(
    chart_calculation_id: i32,
    input: &NatalChartInput,
    positions: &[ObjectPositionFact],
    signals: &[InterpretationSignalRow],
    domicile_rulers: &[crate::domain::DomicileRulerReference],
    house_axes: &[HouseAxisReference],
    catalog: &BasicPayloadCatalog,
    language_code: &str,
) -> BasicPayload {
    build_basic_payload_with_all_references(
        chart_calculation_id,
        input,
        positions,
        signals,
        domicile_rulers,
        house_axes,
        &[],
        catalog,
        language_code,
    )
}

/// Fonction build_basic_payload_with_all_references.
pub fn build_basic_payload_with_all_references(
    chart_calculation_id: i32,
    input: &NatalChartInput,
    positions: &[ObjectPositionFact],
    signals: &[InterpretationSignalRow],
    domicile_rulers: &[crate::domain::DomicileRulerReference],
    house_axes: &[HouseAxisReference],
    lunar_phases: &[LunarPhaseReference],
    catalog: &BasicPayloadCatalog,
    language_code: &str,
) -> BasicPayload {
    build_basic_payload_with_accidental_references(
        chart_calculation_id,
        input,
        positions,
        signals,
        domicile_rulers,
        house_axes,
        lunar_phases,
        &[],
        &[],
        catalog,
        language_code,
    )
}

#[allow(clippy::too_many_arguments)]
/// Fonction build_basic_payload_with_accidental_references.
pub fn build_basic_payload_with_accidental_references(
    chart_calculation_id: i32,
    input: &NatalChartInput,
    positions: &[ObjectPositionFact],
    signals: &[InterpretationSignalRow],
    domicile_rulers: &[crate::domain::DomicileRulerReference],
    house_axes: &[HouseAxisReference],
    lunar_phases: &[LunarPhaseReference],
    accidental_conditions: &[AccidentalDignityConditionReference],
    sect_affinities: &[ObjectSectAffinityReference],
    catalog: &BasicPayloadCatalog,
    language_code: &str,
) -> BasicPayload {
    build_basic_payload_from(BasicPayloadBuilderInput {
        chart_calculation_id,
        input,
        positions,
        signals,
        domicile_rulers,
        house_axes,
        lunar_phases,
        accidental_conditions,
        sect_affinities,
        catalog,
        language_code,
    })
}

/// Construit le payload avec les cuspides et l'école du profil résolu.
pub fn build_basic_payload_with_geometry(
    builder_input: BasicPayloadBuilderInput<'_>,
    cusps: &[crate::domain::HouseCuspFact],
    profile: &crate::domain::CalculationProfileSnapshot,
) -> Result<BasicPayload, crate::shared::error::RuntimeError> {
    build_payload_with_geometry_scores(builder_input, cusps, profile, None)
}

fn build_payload_with_geometry_scores(
    builder_input: BasicPayloadBuilderInput<'_>,
    cusps: &[crate::domain::HouseCuspFact],
    profile: &crate::domain::CalculationProfileSnapshot,
    scores: Option<&[crate::domain::GeometricHouseScore]>,
) -> Result<BasicPayload, crate::shared::error::RuntimeError> {
    use crate::shared::error::RuntimeError;
    let invalid =
        || RuntimeError::InvalidRuntimeTable("invalid selected domicile references".into());
    if builder_input.input.reference_version_id != profile.profile.reference_version_id {
        return Err(invalid());
    }
    if let Some(scores) = scores {
        let houses: HashSet<_> = scores.iter().map(|score| score.house_number).collect();
        if houses.len() != 12
            || builder_input.house_axes.iter().any(|axis| {
                !houses.contains(&axis.house_a_number) || !houses.contains(&axis.house_b_number)
            })
        {
            return Err(invalid());
        }
    }
    let house_rulers = crate::astrology::rulership::house_rulers(cusps, profile)?;
    let graph = crate::astrology::rulership::rulership_graph(builder_input.positions, profile)?;
    let chains = rulership::project_rulership_chains(&graph, builder_input.positions)?;
    let rulers = crate::astrology::rulership::selected_rulership_references(
        builder_input.positions,
        profile,
        builder_input.domicile_rulers,
    )?;
    Ok(build_payload_with_rules(
        builder_input,
        Some((&rulers, &house_rulers, &chains, scores)),
    ))
}

pub(crate) fn build_basic_payload_from(
    builder_input: BasicPayloadBuilderInput<'_>,
) -> BasicPayload {
    build_payload_with_rules(builder_input, None)
}

fn build_payload_with_rules(
    builder_input: BasicPayloadBuilderInput<'_>,
    selected: Option<(
        &[crate::domain::DomicileRulerReference],
        &[crate::astrology::rulership::HouseRuler],
        &[crate::domain::BasicRulershipChain],
        Option<&[crate::domain::GeometricHouseScore]>,
    )>,
) -> BasicPayload {
    let BasicPayloadBuilderInput {
        chart_calculation_id,
        input,
        positions,
        signals,
        domicile_rulers,
        house_axes,
        lunar_phases,
        accidental_conditions,
        sect_affinities,
        catalog,
        language_code,
    } = builder_input;

    let (domicile_rulers, house_rulers, chains, scores) = match selected {
        Some((rulers, houses, chains, scores)) => (rulers, houses, Some(chains), scores),
        None => (domicile_rulers, &[][..], None, None),
    };

    let structural_axis_pairs = structural_axis_pairs_from_positions(positions);
    let angle_object_codes = angle_object_codes_from_positions(positions);
    let locale = crate::features::natal::i18n::locale_key(language_code);
    let mut basic_signals: Vec<BasicSignal> = signals
        .iter()
        .map(|signal| BasicSignal {
            signal_key: signal.signal_key.clone(),
            theme_code: signal.theme_code.clone(),
            title: signal.title.clone(),
            summary: signal.summary.clone(),
            priority_score: signal.priority_score,
            confidence_score: signal.confidence_score,
            interpretive_hint: payload_string(signal, "interpretive_hint"),
            semantic_tags: payload_string_array(signal, "semantic_tags"),
            source_weight: payload_f64(signal, "source_weight"),
            aggregation_group: payload_string(signal, "aggregation_group"),
            aspect_context: payload_aspect_context(signal),
            evidence: payload_value(signal, "evidence"),
        })
        .collect();
    basic_signals.retain(|signal| {
        !is_structural_axis_signal_for_pairs(signal, &structural_axis_pairs)
            && !is_angle_to_angle_aspect_signal(signal, &angle_object_codes)
    });
    basic_signals.truncate(catalog.product_scoring.max_active_signals);

    let angles = build_payload_angles(positions);
    let dignities = build_payload_dignities(positions, &basic_signals, catalog);
    let chart_emphasis = build_chart_emphasis(positions, &dignities, &basic_signals, catalog);
    let rulership_context = build_rulership_context(
        positions,
        &chart_emphasis,
        domicile_rulers,
        house_rulers,
        chains,
        &basic_signals,
        locale,
    );
    let house_axis_emphasis = house_axes::build_house_axis_emphasis(
        house_axes,
        positions,
        &angles,
        &dignities,
        &chart_emphasis,
        &rulership_context,
        &basic_signals,
        catalog,
        locale,
        scores,
    );
    let reading_plan = build_reading_plan(&basic_signals);
    let lunar_phase_context = lunar_phase::build_lunar_phase_context(
        lunar_phases,
        positions,
        &basic_signals,
        &reading_plan,
        locale,
    );
    let has_accidental_references = !accidental_conditions.is_empty()
        && !sect_affinities.is_empty()
        && lunar_phase_context.is_some();
    let contract_version = if has_accidental_references {
        "natal_structured_v14"
    } else if lunar_phase_context.is_some() {
        "natal_structured_v12"
    } else {
        "natal_structured_v11"
    };
    let chart_context = build_chart_context(
        input,
        positions,
        contract_version,
        has_accidental_references.then_some(catalog),
        locale,
    );
    let chart_sect = chart_context.sect.chart_sect.as_deref();
    let active_signal_keys: HashSet<&str> = basic_signals
        .iter()
        .map(|signal| signal.signal_key.as_str())
        .collect();
    let accidental_build = if has_accidental_references {
        accidental_dignities::build_accidental_dignities(
            positions,
            chart_sect,
            accidental_conditions,
            sect_affinities,
            &active_signal_keys,
            catalog,
            locale,
        )
    } else {
        accidental_dignities::AccidentalDignityBuild {
            evaluations: Vec::new(),
            context_by_object: HashMap::new(),
        }
    };
    if has_accidental_references {
        accidental_dignities::apply_accidental_context_to_signals(
            &mut basic_signals,
            &accidental_build.context_by_object,
        );
    }

    let mut chart_emphasis = chart_emphasis;
    if has_accidental_references {
        accidental_dignities::apply_accidental_context_to_emphasis(
            &mut chart_emphasis,
            &accidental_build.evaluations,
        );
    }

    BasicPayload {
        product_code: input.product_code().to_string(),
        chart_calculation_id,
        reference_version_id: input.reference_version_id,
        subject_label: input.subject_label.clone(),
        birth_datetime_utc: input.birth_datetime_utc,
        chart_context,
        positions: positions
            .iter()
            .map(|position| BasicObjectPosition {
                object_code: position.object_code.clone(),
                object_name: position.object_name.clone(),
                longitude_deg: position.longitude_deg,
                sign_id: position.sign_id,
                sign_code: position.sign_code.clone(),
                sign_name: position.sign_name.clone(),
                house_id: position.house_id,
                house_number: position.house_number,
                house_name: position.house_name.clone(),
                motion_state_id: position.motion_state_id,
                sign_context: position_sign_context(position),
                house_context: position_house_context(position),
                house_modality: position_house_modality(position),
                object_context: position_object_context(position),
                motion_context: position_motion_context(position),
                dignity_context: position_dignity_context(position, catalog),
                visibility_context: visibility_context(position),
                accidental_dignity_context: accidental_build
                    .context_by_object
                    .get(&position.object_code)
                    .cloned()
                    .unwrap_or_default(),
            })
            .collect(),
        angles,
        dignities,
        chart_emphasis,
        rulership_context,
        house_axis_emphasis,
        lunar_phase_context,
        accidental_dignities: accidental_build.evaluations,
        signals: basic_signals,
        reading_plan,
    }
}
