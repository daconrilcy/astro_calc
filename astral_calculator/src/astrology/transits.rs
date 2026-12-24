//! Primitives de transits réutilisables par les produits horoscope.

use crate::astrology::angles::shortest_angular_distance;
use crate::astrology::aspects::{aspect_phase, canonical_aspect_orb_deg, AspectPhaseMeasurement};
use crate::domain::{AspectDefinition, ObjectPositionFact};
use crate::domain::{CalculationProfileSnapshot, ChartObject, HouseCuspFact};
use crate::shared::error::RuntimeError;
use chrono::{DateTime, Utc};
use std::collections::{BTreeMap, BTreeSet};

use super::aspects::{detect_profile_aspects, detect_profile_transit_aspects, ProfiledAspectMatch};
use super::house_geometry::{house_number_from_cusps, valid_house_partition};
use super::profile::ProfileContext;

/// Position géocentrique et secteur qu'elle occupe dans le thème natal.
#[derive(Debug, Clone, PartialEq)]
pub struct TransitPositionFact {
    pub position: ObjectPositionFact,
    pub natal_house_number: i32,
}

/// Cible fixe et secteur propre dans le thème natal, angles compris.
#[derive(Debug, Clone, PartialEq)]
pub struct NatalTargetFact {
    pub position: ObjectPositionFact,
    pub natal_house_number: i32,
}

/// Faits d'un instant. Les identifiants des relations sont résolus dans leur cadre respectif.
#[derive(Debug, Clone, PartialEq)]
pub struct InstantTransitFacts {
    pub instant_utc: DateTime<Utc>,
    pub positions: Vec<TransitPositionFact>,
    pub natal_targets: Vec<NatalTargetFact>,
    pub sky_aspects: Vec<ProfiledAspectMatch>,
    pub natal_transits: Vec<ProfiledAspectMatch>,
}

fn invalid_instant(reason: &str) -> RuntimeError {
    RuntimeError::InvalidRuntimeTable(format!("invalid instant facts: {reason}"))
}

fn valid_position(position: &ObjectPositionFact, profile: &CalculationProfileSnapshot) -> bool {
    (0.0..360.0).contains(&position.longitude_deg)
        && position.latitude_deg.is_none_or(f64::is_finite)
        && position
            .apparent_speed_deg_per_day
            .is_none_or(f64::is_finite)
        && position.altitude_deg.is_none_or(f64::is_finite)
        && position.matches_calculation_profile(profile)
        && profile
            .profile
            .body_types
            .contains_key(&position.chart_object_id)
        && !position.object_code.trim().is_empty()
}

fn index_positions<'a>(
    positions: &'a [ObjectPositionFact],
    profile: &CalculationProfileSnapshot,
) -> Result<BTreeMap<i32, &'a ObjectPositionFact>, RuntimeError> {
    let mut indexed = BTreeMap::new();
    let mut codes = BTreeSet::new();
    for position in positions {
        if !valid_position(position, profile)
            || !codes.insert(position.object_code.as_str())
            || indexed.insert(position.chart_object_id, position).is_some()
        {
            return Err(invalid_instant("invalid or duplicate position"));
        }
    }
    Ok(indexed)
}

fn configured_positions(
    objects: &[ChartObject],
    indexed: &BTreeMap<i32, &ObjectPositionFact>,
) -> Result<Vec<ObjectPositionFact>, RuntimeError> {
    if objects.is_empty() || objects.len() != indexed.len() {
        return Err(invalid_instant("incomplete configured sky"));
    }
    let mut ids = BTreeSet::new();
    let mut codes = BTreeSet::new();
    let mut positions = Vec::with_capacity(objects.len());
    for object in objects {
        let position = indexed
            .get(&object.id)
            .ok_or_else(|| invalid_instant("missing configured body"))?;
        if object.swe_id.is_none()
            || !ids.insert(object.id)
            || !codes.insert(object.code.as_str())
            || position.object_code != object.code
        {
            return Err(invalid_instant("inconsistent configured body"));
        }
        positions.push((*position).clone());
    }
    Ok(positions)
}

fn natal_targets(
    indexed: &BTreeMap<i32, &ObjectPositionFact>,
    cusps: &[HouseCuspFact],
    profile: &CalculationProfileSnapshot,
) -> Result<Vec<NatalTargetFact>, RuntimeError> {
    if indexed.len() != profile.profile.body_types.len() || !valid_house_partition(cusps) {
        return Err(invalid_instant("incomplete natal targets or invalid cusps"));
    }
    indexed
        .values()
        .map(|position| {
            let house = house_number_from_cusps(position.longitude_deg, cusps)
                .ok_or_else(|| invalid_instant("invalid natal sector"))?;
            let cusp = cusps
                .iter()
                .find(|cusp| cusp.house_number == house)
                .ok_or_else(|| invalid_instant("missing natal cusp"))?;
            if position.house_number != Some(house) || position.house_id != Some(cusp.house_id) {
                return Err(invalid_instant("inconsistent natal sector"));
            }
            Ok(NatalTargetFact {
                position: (*position).clone(),
                natal_house_number: house,
            })
        })
        .collect()
}

fn order_matches(matches: &mut [ProfiledAspectMatch]) {
    matches.sort_by_key(|matched| (matched.source_id, matched.target_id, matched.aspect_id));
}

/// Calcule les relations du ciel et les transits vers les cibles natales fixes.
/// Les objets configurés sont fournis dans l'ordre du catalogue de référence.
pub fn calculate_instant_facts(
    instant_utc: DateTime<Utc>,
    configured_objects: &[ChartObject],
    sky_positions: &[ObjectPositionFact],
    natal_positions: &[ObjectPositionFact],
    natal_cusps: &[HouseCuspFact],
    profile: &CalculationProfileSnapshot,
) -> Result<InstantTransitFacts, RuntimeError> {
    let sky_index = index_positions(sky_positions, profile)?;
    let natal_index = index_positions(natal_positions, profile)?;
    let sky = configured_positions(configured_objects, &sky_index)?;
    let targets = natal_targets(&natal_index, natal_cusps, profile)?;
    for position in &sky {
        if natal_index
            .get(&position.chart_object_id)
            .is_none_or(|target| {
                target.object_code != position.object_code
                    || target.zodiacal_reference_system_id != position.zodiacal_reference_system_id
                    || target.coordinate_reference_system_id
                        != position.coordinate_reference_system_id
            })
        {
            return Err(invalid_instant("inconsistent sky and natal identities"));
        }
    }
    let natal: Vec<_> = targets
        .iter()
        .map(|target| target.position.clone())
        .collect();
    let mut sky_aspects = detect_profile_aspects(&sky, profile, ProfileContext::SkyToSky)?;
    let mut natal_transits = detect_profile_transit_aspects(&sky, &natal, profile)?;
    order_matches(&mut sky_aspects);
    order_matches(&mut natal_transits);
    let positions = sky
        .into_iter()
        .map(|position| {
            let natal_house_number = house_number_from_cusps(position.longitude_deg, natal_cusps)
                .ok_or_else(|| invalid_instant("invalid transit sector"))?;
            Ok(TransitPositionFact {
                position,
                natal_house_number,
            })
        })
        .collect::<Result<_, RuntimeError>>()?;
    Ok(InstantTransitFacts {
        instant_utc,
        positions,
        natal_targets: targets,
        sky_aspects,
        natal_transits,
    })
}

/// Mesure un transit vers une cible natale fixe dans le temps du transit.
pub fn transit_aspect_phase(
    transit: &ObjectPositionFact,
    natal: &ObjectPositionFact,
    angle: f64,
    exact_threshold: f64,
) -> AspectPhaseMeasurement {
    aspect_phase(
        transit.longitude_deg,
        transit.apparent_speed_deg_per_day,
        natal.longitude_deg,
        Some(0.0),
        angle,
        exact_threshold,
    )
}

#[derive(Debug, Clone)]
/// Aspect transit-vers-natal retenu pour assemblage produit.
pub struct TransitAspectMatch {
    pub transiting_object: String,
    pub natal_target: String,
    pub aspect_code: String,
    pub orb_deg: f64,
    pub natal_house: Option<i32>,
}

/// Retourne les objets mobiles courants utilisés par les horoscopes.
pub fn is_standard_transit_object(code: &str) -> bool {
    !code.trim().is_empty()
}

/// Sélectionne une position transitante standard réelle, en privilégiant l'objet demandé.
pub fn preferred_transit_position<'a>(
    positions: Option<&'a [ObjectPositionFact]>,
    preferred_object_code: &str,
) -> Option<&'a ObjectPositionFact> {
    let positions = positions?;
    positions
        .iter()
        .find(|position| position.object_code == preferred_object_code)
        .or_else(|| {
            positions
                .iter()
                .find(|position| is_standard_transit_object(position.object_code.as_str()))
        })
}

/// Trouve le meilleur aspect majeur entre une position transitante et un thème natal.
pub fn nearest_major_transit_match(
    transit: &ObjectPositionFact,
    natal_positions: &[&ObjectPositionFact],
    max_orb_deg: f64,
    aspect_definitions: &[AspectDefinition],
) -> Option<TransitAspectMatch> {
    let mut best: Option<TransitAspectMatch> = None;
    for natal in natal_positions {
        for aspect in major_aspect_candidates(aspect_definitions) {
            let separation = shortest_angular_distance(transit.longitude_deg, natal.longitude_deg);
            let orb = (separation - aspect.angle_deg).abs();
            if orb > aspect.effective_orb_limit_deg(max_orb_deg) {
                continue;
            }
            if best
                .as_ref()
                .is_some_and(|existing| existing.orb_deg <= orb)
            {
                continue;
            }
            best = Some(TransitAspectMatch {
                transiting_object: transit.object_code.clone(),
                natal_target: format!("natal_{}", natal.object_code),
                aspect_code: aspect.code.to_string(),
                orb_deg: orb,
                natal_house: natal.house_number,
            });
        }
    }
    best
}

/// Retourne l'aspect majeur le plus proche, même hors orbe, pour un fallback contextuel.
pub fn nearest_major_aspect_name_and_orb(
    left_longitude_deg: f64,
    right_longitude_deg: f64,
    aspect_definitions: &[AspectDefinition],
) -> Option<(String, f64)> {
    let separation = shortest_angular_distance(left_longitude_deg, right_longitude_deg);
    let mut best: Option<(String, f64)> = None;
    for aspect in major_aspect_candidates(aspect_definitions) {
        let orb = (separation - aspect.angle_deg).abs();
        if best
            .as_ref()
            .is_none_or(|(_, existing_orb)| orb < *existing_orb)
        {
            best = Some((aspect.code, orb));
        }
    }
    best
}

#[derive(Debug, Clone)]
struct MajorAspectCandidate {
    code: String,
    angle_deg: f64,
    reference_orb_limit_deg: Option<f64>,
}

impl MajorAspectCandidate {
    fn effective_orb_limit_deg(&self, max_orb_deg: f64) -> f64 {
        match self.reference_orb_limit_deg {
            Some(reference_orb) if max_orb_deg > 0.0 => reference_orb.min(max_orb_deg),
            Some(reference_orb) => reference_orb,
            None => max_orb_deg,
        }
    }
}

fn major_aspect_candidates(aspect_definitions: &[AspectDefinition]) -> Vec<MajorAspectCandidate> {
    let from_reference = aspect_definitions
        .iter()
        .filter(|aspect| aspect.family == "major")
        .map(|aspect| MajorAspectCandidate {
            code: aspect.code.clone(),
            angle_deg: aspect.angle,
            reference_orb_limit_deg: canonical_aspect_orb_deg(aspect),
        })
        .collect::<Vec<_>>();

    from_reference
}
