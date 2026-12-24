use chrono::{DateTime, Utc};

use crate::astrology::ephemeris::EphemerisEngine;
use crate::domain::{CalculatedChartFacts, NatalChartInput};
use crate::shared::error::RuntimeError;

use super::chart_context::ChartContextData;

/// Positions du ciel temporaire sans calculer d'aspects ni de maisons.
pub fn calculate_transient_sky_positions<E: EphemerisEngine + ?Sized>(
    engine: &E,
    natal_input: &NatalChartInput,
    instant: DateTime<Utc>,
    objects: &[crate::domain::ChartObject],
    context: &ChartContextData,
    profile: &crate::domain::CalculationProfileSnapshot,
) -> Result<Vec<crate::domain::ObjectPositionFact>, RuntimeError> {
    let mut input = natal_input.clone();
    input.birth_datetime_utc = instant;
    let refs = &context.references;
    if input.reference_version_id != profile.profile.reference_version_id
        || input.zodiacal_reference_system_id != refs.tropical_zodiacal_reference_system_id
        || input.coordinate_reference_system_id != refs.geocentric_coordinate_reference_system_id
    {
        return Err(RuntimeError::InvalidRuntimeTable(
            "inconsistent transient chart profile".into(),
        ));
    }
    let mut positions = engine.profile_geocentric_positions(&input, objects, refs)?;
    crate::astrology::motion::apply_profile_motion(&mut positions, refs, profile)?;
    if !positions
        .iter_mut()
        .all(|position| position.bind_calculation_profile(profile))
    {
        return Err(RuntimeError::InvalidRuntimeTable(
            "invalid transient position facts".into(),
        ));
    }
    Ok(positions)
}

/// Entrées du calcul local temporaire, indépendantes du lieu de naissance.
pub struct LocalChartRequest<'a> {
    pub input: &'a NatalChartInput,
    pub objects: &'a [crate::domain::ChartObject],
    pub sky: &'a [crate::domain::ObjectPositionFact],
    pub aspects: &'a [crate::domain::AspectDefinition],
    pub house_system: &'a crate::domain::HouseSystem,
    pub references: &'a crate::domain::CalculationReferenceData,
    pub profile: &'a crate::domain::CalculationProfileSnapshot,
}

pub struct LocalChartFacts {
    pub chart: serde_json::Value,
    pub placements: Vec<serde_json::Value>,
    pub activations: Vec<serde_json::Value>,
}

fn invalid_local(reason: &str) -> RuntimeError {
    RuntimeError::InvalidRuntimeTable(format!("invalid local chart: {reason}"))
}

/// Calcule les secteurs et les seules paires corps/angle du ciel local.
pub fn calculate_local_chart_facts<E: EphemerisEngine + ?Sized>(
    engine: &E,
    request: LocalChartRequest<'_>,
) -> Result<LocalChartFacts, RuntimeError> {
    let chart = engine.calculate_profile_chart(
        request.input,
        request.objects,
        request.aspects,
        Some(request.house_system),
        request.references,
        request.profile,
        crate::astrology::profile::ProfileContext::SkyToSky,
    )?;
    if !crate::astrology::house_geometry::valid_house_partition(&chart.house_cusps) {
        return Err(invalid_local("invalid house partition"));
    }
    let angles = local_angles(&chart, request.references)?;
    let placements = local_placements(&request, &chart)?;
    let activations = local_activations(&request, &chart, &angles);
    let angle_views: Vec<_> = angles
        .iter()
        .map(|angle| {
            serde_json::json!({
                "object_code": angle.object_code,
                "longitude_deg": angle.longitude_deg,
                "sign_code": angle.sign_code,
            })
        })
        .collect();
    let cusps: Vec<_> = chart
        .house_cusps
        .iter()
        .map(|cusp| {
            serde_json::json!({
                "house_id": cusp.house_id,
                "house_number": cusp.house_number,
                "sign_id": cusp.sign_id,
                "longitude_deg": cusp.longitude_deg,
            })
        })
        .collect();
    Ok(LocalChartFacts {
        chart: serde_json::json!({
            "instant_utc": request.input.birth_datetime_utc,
            "latitude": request.input.latitude_deg,
            "longitude": request.input.longitude_deg,
            "house_system_code": request.house_system.code,
            "angles": angle_views,
            "house_cusps": cusps,
        }),
        placements,
        activations,
    })
}

fn local_angles<'a>(
    chart: &'a CalculatedChartFacts,
    references: &crate::domain::CalculationReferenceData,
) -> Result<Vec<&'a crate::domain::ObjectPositionFact>, RuntimeError> {
    if references.angle_points.len() != 4 {
        return Err(invalid_local("incomplete angle references"));
    }
    references
        .angle_points
        .iter()
        .map(|angle| {
            let mut matches = chart
                .positions
                .iter()
                .filter(|p| p.chart_object_id == angle.chart_object_id);
            let position = matches
                .next()
                .ok_or_else(|| invalid_local("missing angle"))?;
            if matches.next().is_some()
                || !position.longitude_deg.is_finite()
                || !(0.0..360.0).contains(&position.longitude_deg)
            {
                return Err(invalid_local("invalid angle"));
            }
            Ok(position)
        })
        .collect()
}

fn local_placements(
    request: &LocalChartRequest<'_>,
    chart: &CalculatedChartFacts,
) -> Result<Vec<serde_json::Value>, RuntimeError> {
    request
        .sky
        .iter()
        .map(|body| {
            let mut matches = chart
                .positions
                .iter()
                .filter(|p| p.chart_object_id == body.chart_object_id);
            let local = matches
                .next()
                .ok_or_else(|| invalid_local("missing body"))?;
            if matches.next().is_some() || local.longitude_deg != body.longitude_deg {
                return Err(invalid_local("inconsistent geocentric body"));
            }
            let house = crate::astrology::house_geometry::house_number_from_cusps(
                body.longitude_deg,
                &chart.house_cusps,
            )
            .ok_or_else(|| invalid_local("invalid body sector"))?;
            Ok(serde_json::json!({
                "object": body.object_code,
                "local_house": house,
                "longitude_deg": body.longitude_deg,
            }))
        })
        .collect()
}

fn local_activations(
    request: &LocalChartRequest<'_>,
    chart: &CalculatedChartFacts,
    angles: &[&crate::domain::ObjectPositionFact],
) -> Vec<serde_json::Value> {
    let mut activations = Vec::new();
    for body in request.sky {
        for angle in angles {
            for matched in chart.aspects.iter().filter(|aspect| {
                (aspect.source_chart_object_id == body.chart_object_id
                    && aspect.target_chart_object_id == angle.chart_object_id)
                    || (aspect.target_chart_object_id == body.chart_object_id
                        && aspect.source_chart_object_id == angle.chart_object_id)
            }) {
                let notes = matched.calculation_notes_json.as_ref();
                activations.push(serde_json::json!({
                    "source": body.object_code,
                    "angle": angle.object_code,
                    "aspect": matched.aspect_code,
                    "orb_deg": matched.orb_deg,
                    "phase": matched.phase_state,
                    "limit_deg": notes.and_then(|n| n.get("orb_limit_deg")),
                    "rule_id": notes.and_then(|n| n.get("selected_rule_id")),
                    "fallback_definition_id": notes.and_then(|n| n.get("fallback_definition_id")),
                    "orb_reason": notes.and_then(|n| n.get("orb_reason")),
                    "evidence_key": format!("local:{}:{}:{}:{}", request.input.birth_datetime_utc, body.object_code, angle.object_code, matched.aspect_code),
                }));
            }
        }
    }
    activations
}

pub fn calculate_transient_chart_facts<E>(
    ephemeris: &E,
    natal_input: &NatalChartInput,
    reference_datetime_utc: DateTime<Utc>,
    product_code: &str,
    chart_context: &ChartContextData,
) -> Result<CalculatedChartFacts, RuntimeError>
where
    E: EphemerisEngine + ?Sized,
{
    let mut transit_input = natal_input.clone();
    transit_input.birth_datetime_utc = reference_datetime_utc;
    transit_input.product_code = Some(product_code.to_string());
    ephemeris.calculate_chart(
        &transit_input,
        &chart_context.chart_objects,
        &chart_context.aspect_definitions,
        &chart_context.house_system,
        &chart_context.references,
    )
}
