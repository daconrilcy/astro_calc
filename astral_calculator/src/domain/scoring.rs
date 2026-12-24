//! Module astral_calculator\src\domain\scoring.rs du moteur astral_calculator.

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
/// Structure BasicAccidentalScoringSnapshot.
pub struct BasicAccidentalScoringSnapshot {
    pub overall_score_baseline: f64,
    pub overall_score_min: f64,
    pub overall_score_max: f64,
    pub angle_proximity_max_orb_deg: f64,
    pub polarity_bands: Vec<AccidentalPolarityBand>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
/// Structure BasicProductScoringSnapshot.
pub struct BasicProductScoringSnapshot {
    pub sign_house_emphasis_min_score: f64,
    pub object_emphasis_min_score: f64,
    pub max_dominant_signs: usize,
    pub max_dominant_houses: usize,
    pub max_dominant_objects: usize,
    pub max_active_signals: usize,
    pub aspect_min_strength: f64,
    pub max_house_axis_emphasis: usize,
}

use serde::{Deserialize, Serialize};

/// Référence à un fait du calcul, indépendante de la sélection éditoriale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GeometricFactRef {
    Position(i32),
    HouseCusp(i32),
    Aspect(i32, i32, i32),
    Domicile(i32),
    EssentialDignity(i32, String),
    AccidentalDignity(i32, String),
}

/// Terme de la somme géométrique d'une maison.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeometricScoreTerm {
    pub object_id: i32,
    pub factor_code: String,
    pub weight: f64,
    pub value: f64,
    pub contribution: f64,
    pub references: Vec<GeometricFactRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeometricHouseScore {
    pub house_number: i32,
    pub terms: Vec<GeometricScoreTerm>,
    pub total: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeometricDignity {
    pub object_id: i32,
    pub applicable: bool,
    pub rules: Vec<GeometricDignityRule>,
    pub score: Option<GeometricScoreBreakdown>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeometricDignityRule {
    pub code: String,
    pub strength: f64,
    pub source: GeometricDignitySource,
    pub score_delta: Option<f64>,
    pub weight: Option<super::ProfileDignityWeight>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GeometricDignitySource {
    Essential {
        sign_id: i32,
    },
    HouseModality {
        house_number: i32,
        modality: String,
    },
    AngleProximity {
        angle_code: String,
        angle_longitude_deg: f64,
        object_longitude_deg: f64,
        orb_deg: f64,
    },
    Motion {
        state: String,
        state_id: Option<i32>,
    },
    Horizon {
        position: String,
        altitude_deg: Option<f64>,
    },
    Sect {
        chart_sect: String,
        object_affinity: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeometricScoreBreakdown {
    pub baseline: f64,
    pub minimum: f64,
    pub maximum: f64,
    pub delta_sum: f64,
    pub total: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RulershipChain {
    pub source_object_id: i32,
    pub steps: Vec<RulershipStep>,
    pub termination: RulershipTermination,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RulershipTermination {
    SelfRulership { index: usize },
    MutualReception { index: usize },
    Cycle { index: usize },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RulershipStep {
    pub object_id: i32,
    pub sign_id: i32,
    pub ruler_object_id: i32,
    pub weight: f64,
}

#[derive(Debug, Clone)]
pub struct GeometricEvidence {
    pub profile_code: String,
    pub reference_version: String,
    pub convention: String,
    pub house_scores: Vec<GeometricHouseScore>,
    pub rulership_chains: Vec<RulershipChain>,
    pub essential_dignities: Vec<GeometricDignity>,
    pub accidental_dignities: Vec<GeometricDignity>,
    pub lunar_phase: crate::domain::BasicLunarPhaseContext,
}

use super::AccidentalPolarityBand;

use std::collections::{BTreeMap, BTreeSet};

use super::{CalculatedChartFacts, CalculationProfileSnapshot};
use crate::shared::error::RuntimeError;

fn invalid_score() -> RuntimeError {
    RuntimeError::InvalidRuntimeTable("invalid geometric score references".into())
}

/// Sommes par secteur effectif. Chaque facteur du profil contribue au plus une fois par objet.
pub(crate) fn geometric_house_scores(
    facts: &CalculatedChartFacts,
    profile: &CalculationProfileSnapshot,
    rulers: &[(i32, i32)],
    accidental: &[GeometricDignity],
) -> Result<Vec<GeometricHouseScore>, RuntimeError> {
    let weights = &profile.profile.score_parameters.dominance_weights;
    let factors = [
        "chart_ruler",
        "angularity",
        "condition_strength",
        "visibility",
        "most_elevated",
        "luminary_emphasis",
        "house_rulership_load",
        "aspect_centrality",
    ];
    let mut by_code = BTreeMap::new();
    for weight in weights {
        if weight.score_profile_id != profile.profile.score_parameters.dominance_score_profile_id
            || !weight.weight.is_finite()
            || by_code
                .insert(weight.factor_code.as_str(), weight)
                .is_some()
        {
            return Err(invalid_score());
        }
    }
    if by_code.len() != factors.len() || factors.iter().any(|f| !by_code.contains_key(f)) {
        return Err(invalid_score());
    }
    let asc_ruler = rulers
        .iter()
        .find(|(house, _)| *house == 1)
        .map(|(_, object)| *object)
        .ok_or_else(invalid_score)?;
    let asc_sign = facts
        .house_cusps
        .iter()
        .find(|c| c.house_number == 1)
        .map(|c| c.sign_id)
        .ok_or_else(invalid_score)?;
    let ids: BTreeSet<_> = facts.positions.iter().map(|p| p.chart_object_id).collect();
    if ids.len() != facts.positions.len()
        || facts.aspects.iter().any(|a| {
            a.source_chart_object_id == a.target_chart_object_id
                || !ids.contains(&a.source_chart_object_id)
                || !ids.contains(&a.target_chart_object_id)
        })
    {
        return Err(invalid_score());
    }
    let highest = facts
        .positions
        .iter()
        .filter_map(|p| p.altitude_deg)
        .filter(|v| v.is_finite())
        .max_by(f64::total_cmp);
    let mut scores: BTreeMap<i32, GeometricHouseScore> = facts
        .house_cusps
        .iter()
        .map(|c| {
            (
                c.house_number,
                GeometricHouseScore {
                    house_number: c.house_number,
                    terms: vec![],
                    total: 0.0,
                },
            )
        })
        .collect();
    let mut positions: Vec<_> = facts.positions.iter().collect();
    positions.sort_by_key(|p| p.chart_object_id);
    for position in positions {
        let house = position.house_number.ok_or_else(invalid_score)?;
        let score = scores.get_mut(&house).ok_or_else(invalid_score)?;
        let id = position.chart_object_id;
        let mut terms = Vec::new();
        terms.push((
            "chart_ruler",
            f64::from(id == asc_ruler),
            vec![
                GeometricFactRef::HouseCusp(1),
                GeometricFactRef::Domicile(asc_sign),
            ],
        ));
        let angular = position
            .context()
            .and_then(|c| c.house_modality)
            .and_then(|m| m.code)
            .is_some_and(|code| code == "angular");
        let proximity_limit = profile
            .profile
            .score_parameters
            .accidental_parameters
            .angle_proximity_max_orb_deg;
        if !proximity_limit.is_finite() || proximity_limit < 0.0 {
            return Err(invalid_score());
        }
        let mut angular_refs = vec![GeometricFactRef::HouseCusp(house)];
        for angle in facts.positions.iter().filter(|p| {
            p.chart_object_id != id
                && profile
                    .angle_objects
                    .values()
                    .any(|angle| *angle == p.chart_object_id)
        }) {
            let delta = (position.longitude_deg - angle.longitude_deg).rem_euclid(360.0);
            if delta.min(360.0 - delta) <= proximity_limit {
                angular_refs.push(GeometricFactRef::Position(angle.chart_object_id));
            }
        }
        let near_angle = angular_refs.len() > 1;
        terms.push(("angularity", f64::from(angular || near_angle), angular_refs));
        if let Some(breakdown) = accidental
            .iter()
            .find(|d| d.object_id == id)
            .and_then(|d| d.score.as_ref())
        {
            let width = breakdown.maximum - breakdown.minimum;
            if !width.is_finite() || width <= 0.0 {
                return Err(invalid_score());
            }
            let value = (breakdown.total - breakdown.minimum) / width;
            let refs = accidental
                .iter()
                .find(|d| d.object_id == id)
                .into_iter()
                .flat_map(|d| &d.rules)
                .map(|r| GeometricFactRef::AccidentalDignity(id, r.code.clone()))
                .collect();
            terms.push(("condition_strength", value, refs));
        }
        if let Some(altitude) = position.altitude_deg {
            if !altitude.is_finite() {
                return Err(invalid_score());
            }
            terms.push((
                "visibility",
                f64::from(altitude >= 0.0),
                vec![GeometricFactRef::Position(id)],
            ));
            terms.push((
                "most_elevated",
                f64::from(Some(altitude) == highest),
                vec![GeometricFactRef::Position(id)],
            ));
        }
        let luminary = position
            .object_context()
            .and_then(|c| c.is_luminary)
            .unwrap_or(false);
        terms.push((
            "luminary_emphasis",
            f64::from(luminary),
            vec![GeometricFactRef::Position(id)],
        ));
        let ruled: Vec<_> = rulers
            .iter()
            .filter(|(_, ruler)| *ruler == id)
            .map(|(house, _)| GeometricFactRef::HouseCusp(*house))
            .collect();
        terms.push((
            "house_rulership_load",
            ruled.len() as f64 / rulers.len() as f64,
            ruled,
        ));
        let mut peers = BTreeSet::new();
        let mut aspect_refs = Vec::new();
        for aspect in &facts.aspects {
            let a = aspect.source_chart_object_id;
            let b = aspect.target_chart_object_id;
            if a == id || b == id {
                peers.insert(if a == id { b } else { a });
                aspect_refs.push(GeometricFactRef::Aspect(a, b, aspect.aspect_id));
            }
        }
        let denominator = facts.positions.len().saturating_sub(1);
        let centrality = if denominator == 0 {
            0.0
        } else {
            peers.len() as f64 / denominator as f64
        };
        terms.push(("aspect_centrality", centrality, aspect_refs));
        for (code, value, mut references) in terms {
            let weight = by_code[code].weight;
            if !value.is_finite() {
                return Err(invalid_score());
            }
            if !references.contains(&GeometricFactRef::Position(id)) {
                references.push(GeometricFactRef::Position(id));
            }
            let contribution = value * weight;
            score.total += contribution;
            score.terms.push(GeometricScoreTerm {
                object_id: id,
                factor_code: code.into(),
                weight,
                value,
                contribution,
                references,
            });
        }
    }
    Ok(scores.into_values().collect())
}

/// Identité du profil ayant produit les faits du calcul.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CalculationProfileProvenance {
    pub profile_id: i32,
    pub reference_version_id: i32,
    pub profile_code: String,
    pub version: String,
}

impl From<&super::CalculationProfileSnapshot> for CalculationProfileProvenance {
    fn from(profile: &super::CalculationProfileSnapshot) -> Self {
        Self {
            profile_id: profile.profile.id,
            reference_version_id: profile.profile.reference_version_id,
            profile_code: profile.profile.code.clone(),
            version: profile.version.clone(),
        }
    }
}

impl super::ObjectPositionFact {
    pub fn bind_calculation_profile(
        &mut self,
        profile: &super::CalculationProfileSnapshot,
    ) -> bool {
        let facts = self.facts_json.get_or_insert_with(|| serde_json::json!({}));
        let Some(object) = facts.as_object_mut() else {
            return false;
        };
        object.insert(
            "calculation_profile".into(),
            serde_json::json!(CalculationProfileProvenance::from(profile)),
        );
        true
    }

    pub fn matches_calculation_profile(&self, profile: &super::CalculationProfileSnapshot) -> bool {
        self.facts_json
            .as_ref()
            .and_then(|facts| facts.get("calculation_profile"))
            .and_then(|value| {
                serde_json::from_value::<CalculationProfileProvenance>(value.clone()).ok()
            })
            .is_some_and(|identity| identity == CalculationProfileProvenance::from(profile))
    }
}
