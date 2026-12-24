//! Module astral_calculator\src\features\simplified\facts.rs du moteur astral_calculator.

use chrono::{DateTime, Utc};

use super::catalog::SimplifiedCatalog;
use super::ephemeris_calc::{
    dedupe_preserve_order, distance_to_sign_boundary_deg, sample_positions,
};
use super::resolve::ResolvedSimplifiedInput;
use super::response::{AmbiguousSignFactResponse, CuspWarningResponse, SignFactResponse};
use super::uncertainty_window::build_sampling_schedule;
use crate::astrology::ephemeris::{EphemerisEngine, GeocentricSamples};
use crate::astrology::zodiac::sign_for_longitude;
use crate::domain::{ChartObject, SignReference};
use crate::shared::error::RuntimeError;

pub const RELIABILITY_STABLE: &str = "stable_across_uncertainty_window";
pub const RELIABILITY_AMBIGUOUS: &str = "ambiguous_across_uncertainty_window";
pub const RELIABILITY_DECLARED: &str = "calculated_from_declared_datetime";

#[derive(Debug, Clone)]
/// Structure CollectedSignFacts.
pub struct CollectedSignFacts {
    pub facts: Vec<SignFactResponse>,
    pub ambiguous_facts: Vec<AmbiguousSignFactResponse>,
    pub cusp_warnings: Vec<CuspWarningResponse>,
}

/// Fonction collect_window_sign_facts.
pub fn collect_window_sign_facts<E: EphemerisEngine + ?Sized>(
    ephemeris: &E,
    _resolved: &ResolvedSimplifiedInput,
    catalog: &SimplifiedCatalog,
    chart_objects: &[ChartObject],
    signs: &[SignReference],
    window_start: DateTime<Utc>,
    window_end: DateTime<Utc>,
) -> Result<CollectedSignFacts, RuntimeError> {
    let samples = build_sampling_schedule(window_start, window_end, catalog);
    let planets: Vec<_> = chart_objects
        .iter()
        .filter(|object| object.swe_id.is_some())
        .collect();
    let bodies: Vec<_> = planets.iter().filter_map(|object| object.swe_id).collect();
    let mut observations = vec![Vec::new(); planets.len()];
    let mut last_longitudes = vec![None; planets.len()];
    for sample in samples {
        let positions = sample_positions(ephemeris, sample, &bodies)?;
        for (index, position) in positions.positions.iter().enumerate() {
            let sign = sign_for_longitude(signs, position.longitude)?;
            observations[index].push(sign.code.clone());
            last_longitudes[index] = Some(position.longitude);
        }
    }

    let mut facts = Vec::new();
    let mut ambiguous_facts = Vec::new();
    let mut cusp_warnings = Vec::new();
    for (index, object) in planets.iter().enumerate() {
        let unique = dedupe_preserve_order(&observations[index]);
        if unique.len() == 1 {
            facts.push(SignFactResponse {
                object_code: object.code.clone(),
                fact_type: "sign".into(),
                sign_code: unique[0].clone(),
                reliability: RELIABILITY_STABLE.into(),
                longitude_deg: last_longitudes[index],
            });
        } else {
            ambiguous_facts.push(AmbiguousSignFactResponse {
                object_code: object.code.clone(),
                fact_type: "sign".into(),
                possible_sign_codes: unique,
                reliability: RELIABILITY_AMBIGUOUS.into(),
            });
        }
        if let Some(longitude) = last_longitudes[index] {
            add_cusp_warning(&mut cusp_warnings, &object.code, longitude, catalog);
        }
    }

    Ok(CollectedSignFacts {
        facts,
        ambiguous_facts,
        cusp_warnings,
    })
}

/// Construit les faits déclarés à partir des positions déjà calculées.
pub fn collect_declared_sign_facts(
    positions: &GeocentricSamples,
    chart_objects: &[ChartObject],
    signs: &[SignReference],
    catalog: &SimplifiedCatalog,
) -> Result<CollectedSignFacts, RuntimeError> {
    let mut values = Vec::new();
    for object in chart_objects
        .iter()
        .filter(|object| object.swe_id.is_some())
    {
        let position = positions
            .positions
            .iter()
            .find(|p| Some(p.body) == object.swe_id)
            .ok_or_else(|| RuntimeError::Ephemeris("missing shared position".into()))?;
        let sign = sign_for_longitude(signs, position.longitude)?;
        values.push((object.code.clone(), sign.code.clone(), position.longitude));
    }
    Ok(declared_facts(values, catalog))
}

/// Réutilise les positions du thème lorsque la géométrie est demandée.
pub fn collect_chart_sign_facts(
    positions: &[crate::domain::ObjectPositionFact],
    objects: &[ChartObject],
    catalog: &SimplifiedCatalog,
) -> Result<CollectedSignFacts, RuntimeError> {
    let mut values = Vec::new();
    for object in objects.iter().filter(|object| object.swe_id.is_some()) {
        let position = positions
            .iter()
            .find(|p| p.chart_object_id == object.id)
            .ok_or_else(|| RuntimeError::Ephemeris("missing shared position".into()))?;
        values.push((
            object.code.clone(),
            position.sign_code.clone(),
            position.longitude_deg,
        ));
    }
    Ok(declared_facts(values, catalog))
}

fn declared_facts(
    values: Vec<(String, String, f64)>,
    catalog: &SimplifiedCatalog,
) -> CollectedSignFacts {
    let mut facts = Vec::new();
    let mut cusp_warnings = Vec::new();
    for (code, sign, longitude) in values {
        add_cusp_warning(&mut cusp_warnings, &code, longitude, catalog);
        facts.push(SignFactResponse {
            object_code: code,
            fact_type: "sign".into(),
            sign_code: sign,
            reliability: RELIABILITY_DECLARED.into(),
            longitude_deg: Some(longitude),
        });
    }
    CollectedSignFacts {
        facts,
        ambiguous_facts: Vec::new(),
        cusp_warnings,
    }
}

fn add_cusp_warning(
    warnings: &mut Vec<CuspWarningResponse>,
    code: &str,
    longitude: f64,
    catalog: &SimplifiedCatalog,
) {
    let orb = distance_to_sign_boundary_deg(longitude);
    if orb <= catalog.policy.cusp_warning_orb_deg {
        warnings.push(CuspWarningResponse {
            object_code: code.into(),
            message_code: "near_zodiac_boundary".into(),
            orb_deg: orb,
        });
    }
}
