//! Résolution des maîtres par le signe des cuspides et le profil choisi.

use crate::astrology::house_geometry::valid_house_partition;
use crate::astrology::zodiac::zodiac_slot_for_longitude;
use crate::domain::{
    CalculationProfileSnapshot, DomicileRulerReference, HouseCuspFact, ObjectPositionFact,
    ProfileBodyClass, ProfileDomicile,
};
use crate::shared::error::RuntimeError;
use std::collections::{BTreeMap, HashMap};

/// Maîtrise d'une maison dans le profil demandé.
#[derive(Debug, Clone, PartialEq)]
pub struct HouseRuler {
    pub house_number: i32,
    pub sign_id: i32,
    pub object_id: i32,
    pub weight: f64,
}

/// Résout les douze maîtrises depuis les cuspides et un seul profil.
pub fn house_rulers(
    cusps: &[HouseCuspFact],
    profile: &CalculationProfileSnapshot,
) -> Result<Vec<HouseRuler>, RuntimeError> {
    let invalid = || RuntimeError::InvalidRuntimeTable("invalid house rulership references".into());
    if !valid_house_partition(cusps) || profile.signs.len() != 12 || profile.domiciles.len() != 12 {
        return Err(invalid());
    }
    cusps
        .iter()
        .map(|cusp| {
            let slot = zodiac_slot_for_longitude(cusp.longitude_deg) as usize;
            let sign = &profile.signs[slot - 1];
            if sign.id != cusp.sign_id {
                return Err(invalid());
            }
            let mut rules = profile
                .domiciles
                .iter()
                .filter(|rule| rule.sign_id == sign.id);
            let rule = rules.next().ok_or_else(invalid)?;
            if rules.next().is_some()
                || !rule.weight.is_finite()
                || !profile
                    .profile
                    .body_types
                    .contains_key(&rule.chart_object_id)
            {
                return Err(invalid());
            }
            Ok(HouseRuler {
                house_number: cusp.house_number,
                sign_id: sign.id,
                object_id: rule.chart_object_id,
                weight: rule.weight,
            })
        })
        .collect()
}

pub use crate::domain::{RulershipChain, RulershipStep, RulershipTermination};

fn invalid_graph() -> RuntimeError {
    RuntimeError::InvalidRuntimeTable("invalid rulership graph references".into())
}

/// Sélectionne les références de domicile de l'école et de la version demandées.
pub fn selected_rulership_references(
    positions: &[ObjectPositionFact],
    profile: &CalculationProfileSnapshot,
    references: &[DomicileRulerReference],
) -> Result<Vec<DomicileRulerReference>, RuntimeError> {
    if profile.signs.len() != 12 || profile.domiciles.len() != 12 {
        return Err(invalid_graph());
    }
    profile
        .domiciles
        .iter()
        .map(|domicile| {
            let mut matches = references.iter().filter(|rule| {
                rule.astral_system_id == profile.profile.astral_system_id
                    && rule.reference_version_id == Some(profile.profile.reference_version_id)
                    && rule.sign_id == domicile.sign_id
            });
            let rule = matches.next().ok_or_else(invalid_graph)?;
            let sign_matches = profile
                .signs
                .iter()
                .any(|sign| sign.id == rule.sign_id && sign.code == rule.sign_code);
            let object_matches = positions.iter().any(|position| {
                position.chart_object_id == rule.chart_object_id
                    && position.object_code == rule.object_code
            });
            if matches.next().is_some()
                || rule.chart_object_id != domicile.chart_object_id
                || !rule.is_primary
                || !rule.weight.is_finite()
                || rule.weight != domicile.weight
                || !sign_matches
                || !object_matches
            {
                return Err(invalid_graph());
            }
            Ok(rule.clone())
        })
        .collect()
}

/// Construit les chaînes de tous les corps du profil, avant toute sélection.
pub fn rulership_graph(
    positions: &[ObjectPositionFact],
    profile: &CalculationProfileSnapshot,
) -> Result<Vec<RulershipChain>, RuntimeError> {
    let sources: Vec<_> = profile
        .profile
        .body_types
        .iter()
        .filter_map(|(&id, class)| is_ruling_body(*class).then_some(id))
        .collect();
    if sources.is_empty() || profile.signs.len() != 12 || profile.domiciles.len() != 12 {
        return Err(invalid_graph());
    }
    let signs: HashMap<_, _> = profile
        .signs
        .iter()
        .map(|s| (s.id, s.code.as_str()))
        .collect();
    let codes: std::collections::HashSet<_> =
        positions.iter().map(|p| p.object_code.as_str()).collect();
    if signs.len() != 12
        || codes.len() != positions.len()
        || positions.iter().any(|position| {
            signs
                .get(&position.sign_id)
                .is_none_or(|code| *code != position.sign_code)
                || !position.longitude_deg.is_finite()
                || profile
                    .signs
                    .get((zodiac_slot_for_longitude(position.longitude_deg) - 1) as usize)
                    .is_none_or(|sign| sign.id != position.sign_id)
        })
        || profile.domiciles.iter().any(|ruler| {
            !signs.contains_key(&ruler.sign_id)
                || !sources.contains(&ruler.chart_object_id)
                || !ruler.weight.is_finite()
        })
    {
        return Err(invalid_graph());
    }
    rulership_graph_for_sources(positions, &profile.domiciles, &sources)
}

fn is_ruling_body(class: ProfileBodyClass) -> bool {
    matches!(
        class,
        ProfileBodyClass::Luminary
            | ProfileBodyClass::PersonalPlanet
            | ProfileBodyClass::SocialPlanet
            | ProfileBodyClass::TranspersonalPlanet
    )
}

/// Parcours commun, également utilisé par le montage historique.
pub(crate) fn rulership_graph_for_sources(
    positions: &[ObjectPositionFact],
    domiciles: &[ProfileDomicile],
    sources: &[i32],
) -> Result<Vec<RulershipChain>, RuntimeError> {
    let by_object: HashMap<_, _> = positions.iter().map(|p| (p.chart_object_id, p)).collect();
    let by_sign: HashMap<_, _> = domiciles.iter().map(|r| (r.sign_id, r)).collect();
    if by_object.len() != positions.len() || by_sign.len() != domiciles.len() {
        return Err(invalid_graph());
    }
    sources
        .iter()
        .map(|&source| trace_chain(source, &by_object, &by_sign))
        .collect()
}

fn trace_chain(
    source: i32,
    positions: &HashMap<i32, &ObjectPositionFact>,
    rulers: &HashMap<i32, &ProfileDomicile>,
) -> Result<RulershipChain, RuntimeError> {
    let mut seen = BTreeMap::new();
    let mut steps = Vec::new();
    let mut current = source;
    loop {
        seen.insert(current, steps.len());
        let position = positions.get(&current).ok_or_else(invalid_graph)?;
        let ruler = rulers.get(&position.sign_id).ok_or_else(invalid_graph)?;
        if !ruler.weight.is_finite() || !positions.contains_key(&ruler.chart_object_id) {
            return Err(invalid_graph());
        }
        let next = ruler.chart_object_id;
        steps.push(RulershipStep {
            object_id: current,
            sign_id: position.sign_id,
            ruler_object_id: next,
            weight: ruler.weight,
        });
        if let Some(&index) = seen.get(&next) {
            let length = steps.len() - index;
            let termination = match length {
                1 => RulershipTermination::SelfRulership { index },
                2 => RulershipTermination::MutualReception { index },
                _ => RulershipTermination::Cycle { index },
            };
            return Ok(RulershipChain {
                source_object_id: source,
                steps,
                termination,
            });
        }
        current = next;
    }
}
