//! Module astral_calculator\src\features\simplified\service.rs du moteur astral_calculator.

use std::path::Path;

use super::catalog::SimplifiedCatalog;
use super::ephemeris_calc::sample_positions;
use super::facts::{
    collect_chart_sign_facts, collect_declared_sign_facts, collect_window_sign_facts,
};
use super::payload::build_response;
use super::request::AstroSimplifiedNatalRequest;
use super::resolve::{
    build_uncertainty_window, declared_datetime_utc, validate_and_resolve, ANGULAR_SCOPE,
    PLANETARY_SCOPE,
};
use super::response::{AstroSimplifiedNatalResponse, RECOMMENDED_SIMPLIFIED_PROFILE_CODE};
use crate::application::chart_context::load_default_chart_context;
use crate::application::ports::{
    NatalReferenceStore, ReferenceSystemResolver, ReferenceVersionProvider, SimplifiedCatalogStore,
};
use crate::application::transient_chart::calculate_transient_chart_facts;
use crate::astrology::aspects::detect_aspects;
use crate::astrology::ephemeris::{EphemerisEngine, GeocentricSamples};
use crate::astrology::validation::validate_calculation_references;
use crate::domain::{AspectDefinition, CalculationReferenceData, ChartObject};
use crate::domain::{CalculatedChartFacts, NatalChartInput, ObjectPositionFact};
use crate::shared::error::RuntimeError;

impl AstroSimplifiedNatalRequest {
    /// Présente uniquement les signes stables comme faits interprétables.
    pub fn present_window_signs(
        summary: &crate::astrology::uncertainty::WindowSummary,
        profile: &crate::domain::CalculationProfileSnapshot,
        objects: &[crate::domain::ChartObject],
        cusp_warning_orb_deg: f64,
    ) -> Result<serde_json::Value, RuntimeError> {
        let collected = super::facts::collect_summary_sign_facts(
            summary,
            profile,
            objects,
            cusp_warning_orb_deg,
        )?;
        Ok(serde_json::json!({
            "facts": collected.facts,
            "ambiguous_facts": collected.ambiguous_facts,
            "cusp_warnings": collected.cusp_warnings,
        }))
    }
}

/// Fonction calculate_simplified_natal.
pub async fn calculate_simplified_natal<R, S, E>(
    repository: &R,
    simplified_catalogs: &S,
    ephemeris: &E,
    _ephemeris_path: &Path,
    request: AstroSimplifiedNatalRequest,
) -> Result<AstroSimplifiedNatalResponse, RuntimeError>
where
    R: ReferenceSystemResolver + ReferenceVersionProvider + NatalReferenceStore,
    S: SimplifiedCatalogStore,
    E: EphemerisEngine,
{
    if request.birth.time.is_some() && request.birth.timezone.is_none() {
        return Err(RuntimeError::InvalidEngineRequest(
            "birth.time requires birth.timezone".into(),
        ));
    }

    let catalog = simplified_catalogs.simplified_catalog().await?;
    let profile_feature_exclusions = simplified_catalogs.profile_feature_exclusions().await?;
    let resolved = validate_and_resolve(&request, &catalog)?;
    if SimplifiedCatalog::profile_feature_exclusions_for(
        &profile_feature_exclusions,
        RECOMMENDED_SIMPLIFIED_PROFILE_CODE,
        &resolved.computed_scope,
    )
    .is_empty()
    {
        return Err(RuntimeError::InvalidRuntimeTable(
            "missing active astral_simplified_profile_feature_exclusions for natal_simplified"
                .into(),
        ));
    }

    let house_system_id = repository
        .house_system_id_by_code(&resolved.house_system_code)
        .await?;
    let chart_context = load_default_chart_context(repository, house_system_id).await?;
    let zodiacal_id = repository
        .zodiacal_reference_system_id_by_key(&resolved.zodiac_key)
        .await?;
    let coordinate_id = chart_context
        .references
        .geocentric_coordinate_reference_system_id;
    let chart_objects = &chart_context.chart_objects;
    let aspect_definitions = chart_context.aspect_definitions.clone();
    let references = &chart_context.references;
    validate_calculation_references(references)?;

    let (collected, chart_facts) = match resolved.computed_scope.as_str() {
        ANGULAR_SCOPE => {
            let instant = required_declared_datetime(&resolved)?;
            let input = build_angular_natal_input(
                &resolved,
                instant,
                chart_context.reference_version_id,
                zodiacal_id,
                coordinate_id,
                house_system_id,
            )?;
            let chart = calculate_transient_chart_facts(
                ephemeris,
                &input,
                instant,
                "simplified",
                &chart_context,
            )?;
            let collected = collect_chart_sign_facts(&chart.positions, chart_objects, &catalog)?;
            (collected, Some(chart))
        }
        PLANETARY_SCOPE => {
            let instant = required_declared_datetime(&resolved)?;
            let bodies: Vec<_> = chart_objects.iter().filter_map(|o| o.swe_id).collect();
            let samples = sample_positions(ephemeris, instant, &bodies)?;
            let collected =
                collect_declared_sign_facts(&samples, chart_objects, &references.signs, &catalog)?;
            let chart = build_planetary_only_facts(
                &samples,
                chart_objects,
                &aspect_definitions,
                references,
                zodiacal_id,
                coordinate_id,
            )?;
            (collected, Some(chart))
        }
        _ => {
            let (start, end) = build_uncertainty_window(&resolved, &catalog)?;
            let collected = collect_window_sign_facts(
                ephemeris,
                &resolved,
                &catalog,
                chart_objects,
                &references.signs,
                start,
                end,
            )?;
            (collected, None)
        }
    };

    Ok(build_response(
        &resolved,
        &catalog,
        &profile_feature_exclusions,
        collected,
        chart_facts.as_ref(),
    ))
}

/// Assemble les faits sans lieu à partir des mêmes positions géocentriques.
fn build_planetary_only_facts(
    samples: &GeocentricSamples,
    chart_objects: &[ChartObject],
    aspect_definitions: &[AspectDefinition],
    references: &CalculationReferenceData,
    zodiacal_reference_system_id: i32,
    coordinate_reference_system_id: i32,
) -> Result<CalculatedChartFacts, RuntimeError> {
    let mut positions = Vec::new();
    for object in chart_objects.iter().filter(|o| o.swe_id.is_some()) {
        let sample = samples
            .positions
            .iter()
            .find(|p| Some(p.body) == object.swe_id)
            .ok_or_else(|| RuntimeError::Ephemeris("missing shared position".into()))?;
        let sign =
            crate::astrology::zodiac::sign_for_longitude(&references.signs, sample.longitude)?;
        let motion = crate::astrology::motion::motion_state_for_speed(
            Some(sample.longitude_speed),
            &references.motion_states,
        );
        positions.push(ObjectPositionFact {
            chart_object_id: object.id,
            object_code: object.code.clone(),
            object_name: object.name.clone(),
            zodiacal_reference_system_id,
            coordinate_reference_system_id,
            sign_id: sign.id,
            sign_code: sign.code.clone(),
            sign_name: sign.name.clone(),
            house_id: None,
            house_number: None,
            house_name: None,
            motion_state_id: motion.map(|state| state.id),
            horizon_position_id: None,
            longitude_deg: sample.longitude,
            latitude_deg: Some(sample.latitude),
            apparent_speed_deg_per_day: Some(sample.longitude_speed),
            altitude_deg: None,
            is_visible: None,
            facts_json: None,
        });
    }
    Ok(CalculatedChartFacts {
        aspects: detect_aspects(&positions, aspect_definitions),
        positions,
        house_cusps: Vec::new(),
    })
}

fn required_declared_datetime(
    resolved: &super::resolve::ResolvedSimplifiedInput,
) -> Result<chrono::DateTime<chrono::Utc>, RuntimeError> {
    declared_datetime_utc(resolved)?
        .ok_or_else(|| RuntimeError::InvalidEngineRequest("missing declared datetime".into()))
}

fn required_latitude(
    resolved: &super::resolve::ResolvedSimplifiedInput,
) -> Result<f64, RuntimeError> {
    resolved
        .latitude
        .ok_or_else(|| RuntimeError::InvalidEngineRequest("missing latitude".into()))
}

fn required_longitude(
    resolved: &super::resolve::ResolvedSimplifiedInput,
) -> Result<f64, RuntimeError> {
    resolved
        .longitude
        .ok_or_else(|| RuntimeError::InvalidEngineRequest("missing longitude".into()))
}

fn build_angular_natal_input(
    resolved: &super::resolve::ResolvedSimplifiedInput,
    birth_datetime_utc: chrono::DateTime<chrono::Utc>,
    reference_version_id: i32,
    zodiacal_reference_system_id: i32,
    coordinate_reference_system_id: i32,
    house_system_id: i32,
) -> Result<NatalChartInput, RuntimeError> {
    Ok(NatalChartInput {
        subject_label: None,
        birth_datetime_utc,
        latitude_deg: required_latitude(resolved)?,
        longitude_deg: required_longitude(resolved)?,
        altitude_m: Some(0.0),
        reference_version_id,
        calculation_profile_id: None,
        zodiacal_reference_system_id,
        coordinate_reference_system_id,
        house_system_id,
        product_code: Some("simplified".to_string()),
        language_code: None,
        client_idempotency_key: None,
    })
}
