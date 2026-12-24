//! Vue autonome des faits calculés, indépendante de la sélection éditoriale.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::facts_dictionary::{
    aspect_dictionary, base_dictionary, geometry_dictionary, validate_dictionary,
};
use crate::application::ports::{CandidateFactProvenance, StoredCandidateChart};
use crate::domain::{
    AspectFact, BasicLunarPhaseContext, BasicSectContext, CalculationProfileSnapshot,
    CalculationReferenceData, ChartObject, CivilPrecision, EssentialDignityRuleReference,
    GeometricDignity, GeometricEvidence, GeometricHouseScore, HouseCuspFact, HouseSystem,
    ObjectPositionFact, RulershipChain,
};
use crate::shared::error::RuntimeError;

pub const NATAL_FACTS_VERSION: &str = "natal_facts_v1";

/// Références de la même révision que les faits.
pub struct NatalFactsContext<'a> {
    pub objects: &'a [ChartObject],
    pub references: &'a CalculationReferenceData,
    pub house_system: &'a HouseSystem,
    pub essential_rules: &'a [EssentialDignityRuleReference],
    pub zodiacal_system_label: &'a str,
    pub coordinate_system_label: &'a str,
    pub sect: &'a BasicSectContext,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedFactsInput {
    pub civil_date: chrono::NaiveDate,
    pub civil_time: chrono::NaiveTime,
    pub timezone: String,
    pub utc_offset_seconds: i32,
    pub instant_utc: DateTime<Utc>,
    pub latitude_deg: f64,
    pub longitude_deg: f64,
    pub altitude_m: Option<f64>,
    pub zodiacal_reference_system_id: i32,
    pub coordinate_reference_system_id: i32,
    pub house_system_id: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum FactsPrecision {
    Exact,
    Uncertain { reason: String },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FactDictionary {
    pub objects: BTreeMap<String, Value>,
    pub signs: BTreeMap<String, Value>,
    pub houses: BTreeMap<String, Value>,
    pub angles: BTreeMap<String, Value>,
    pub motion_states: BTreeMap<String, Value>,
    pub horizon_positions: BTreeMap<String, Value>,
    pub aspects: BTreeMap<String, Value>,
    pub orb_rules: BTreeMap<String, Value>,
    pub essential_rules: BTreeMap<String, Value>,
    pub accidental_conditions: BTreeMap<String, Value>,
    pub sect_affinities: BTreeMap<String, Value>,
    pub score_factors: BTreeMap<String, Value>,
    pub domiciles: BTreeMap<String, Value>,
    pub lunar_phase: Value,
    pub systems: Value,
    pub profile: Value,
    pub units: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedHouseCusp {
    #[serde(flatten)]
    pub cusp: HouseCuspFact,
    pub ruler_object_id: i32,
    pub ruler_weight: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NatalGeometryFacts {
    pub convention: String,
    pub house_scores: Vec<GeometricHouseScore>,
    pub rulership_chains: Vec<RulershipChain>,
    pub essential_dignities: Vec<GeometricDignity>,
    pub accidental_dignities: Vec<GeometricDignity>,
    pub lunar_phase: BasicLunarPhaseContext,
    pub sect: BasicSectContext,
}

/// Tous les faits précèdent tout filtrage de lecture.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NatalFacts {
    pub contract_version: String,
    pub input: ResolvedFactsInput,
    pub precision: FactsPrecision,
    pub provenance: CandidateFactProvenance,
    pub engine_version: String,
    pub ephemeris_version: String,
    pub dictionary: FactDictionary,
    pub positions: Vec<ObjectPositionFact>,
    pub house_cusps: Vec<ResolvedHouseCusp>,
    pub aspects: Vec<AspectFact>,
    pub structural_exclusions: Vec<[i32; 2]>,
    pub geometry: NatalGeometryFacts,
}

pub(super) fn invalid() -> RuntimeError {
    RuntimeError::InvalidRuntimeTable("inconsistent autonomous natal facts".into())
}

pub(super) fn key(id: i32) -> String {
    id.to_string()
}

fn resolved_input(chart: &StoredCandidateChart) -> Result<ResolvedFactsInput, RuntimeError> {
    let CivilPrecision::Exact {
        time,
        timezone,
        utc_offset_seconds,
    } = &chart.identity.provenance.civil_precision
    else {
        return Err(invalid());
    };
    let zone: Tz = timezone.parse().map_err(|_| invalid())?;
    let local = chart.input.birth_datetime_utc.with_timezone(&zone);
    let offset = chrono::Offset::fix(local.offset()).local_minus_utc();
    if local.time() != *time || utc_offset_seconds.is_some_and(|v| v != offset) {
        return Err(invalid());
    }
    Ok(ResolvedFactsInput {
        civil_date: local.date_naive(),
        civil_time: *time,
        timezone: timezone.clone(),
        utc_offset_seconds: offset,
        instant_utc: chart.input.birth_datetime_utc,
        latitude_deg: chart.input.latitude_deg,
        longitude_deg: chart.input.longitude_deg,
        altitude_m: chart.input.altitude_m,
        zodiacal_reference_system_id: chart.input.zodiacal_reference_system_id,
        coordinate_reference_system_id: chart.input.coordinate_reference_system_id,
        house_system_id: chart.input.house_system_id,
    })
}

fn resolved_cusps(
    chart: &StoredCandidateChart,
    profile: &CalculationProfileSnapshot,
) -> Result<Vec<ResolvedHouseCusp>, RuntimeError> {
    let rulers = crate::astrology::rulership::house_rulers(&chart.facts.house_cusps, profile)?;
    chart
        .facts
        .house_cusps
        .iter()
        .map(|cusp| {
            let ruler = rulers
                .iter()
                .find(|r| r.house_number == cusp.house_number)
                .ok_or_else(invalid)?;
            Ok(ResolvedHouseCusp {
                cusp: cusp.clone(),
                ruler_object_id: ruler.object_id,
                ruler_weight: ruler.weight,
            })
        })
        .collect()
}

fn exclusions(context: &NatalFactsContext<'_>) -> Result<Vec<[i32; 2]>, RuntimeError> {
    let mut pairs = BTreeSet::new();
    for angle in &context.references.angle_points {
        let opposite = angle.opposite_angle_code.as_ref().ok_or_else(invalid)?;
        let other = context
            .references
            .angle_points
            .iter()
            .find(|a| &a.code == opposite && a.opposite_angle_code.as_deref() == Some(&angle.code))
            .ok_or_else(invalid)?;
        let mut pair = [angle.chart_object_id, other.chart_object_id];
        pair.sort_unstable();
        if pair[0] == pair[1] {
            return Err(invalid());
        }
        pairs.insert(pair);
    }
    if pairs.len() != 2 {
        return Err(invalid());
    }
    Ok(pairs.into_iter().collect())
}

/// Construit une vue complète à partir d'un thème exact validé et de ses preuves.
pub fn build_natal_facts(
    chart: &StoredCandidateChart,
    profile: &CalculationProfileSnapshot,
    evidence: &GeometricEvidence,
    context: &NatalFactsContext<'_>,
) -> Result<NatalFacts, RuntimeError> {
    if evidence.profile_code != profile.profile.code
        || evidence.reference_version != profile.version
        || chart.identity.calculation_profile_version_id != profile.profile.id
        || chart.input.reference_version_id != profile.profile.reference_version_id
        || chart.input.house_system_id != context.house_system.id
        || chart.identity.provenance.astrology_profile.code() != profile.profile.code
    {
        return Err(invalid());
    }
    let sun = chart
        .facts
        .positions
        .iter()
        .find(|p| p.object_code == evidence.lunar_phase.sun_object_code)
        .ok_or_else(invalid)?;
    let horizon = sun.visibility_context().and_then(|v| v.horizon_position);
    if context.sect.chart_sect.is_none()
        || context.sect.source.is_none()
        || context.sect.sun_horizon_position.is_none()
        || context.sect.sun_horizon_position != horizon
    {
        return Err(invalid());
    }
    crate::application::chart_context::validate_candidate_facts(&chart.facts, profile)?;
    crate::application::chart_context::validate_candidate_systems(&chart.facts, &chart.input)?;
    let input = resolved_input(chart)?;
    let mut dictionary = base_dictionary(chart, profile, context);
    aspect_dictionary(&mut dictionary, chart, profile)?;
    geometry_dictionary(&mut dictionary, profile, evidence, context)?;
    validate_dictionary(chart, profile, evidence, &dictionary)?;
    Ok(NatalFacts {
        contract_version: NATAL_FACTS_VERSION.into(),
        input,
        precision: FactsPrecision::Exact,
        provenance: chart.identity.provenance.clone(),
        engine_version: chart.options.engine_version.clone(),
        ephemeris_version: chart.options.ephemeris_version.clone(),
        dictionary,
        positions: chart.facts.positions.clone(),
        house_cusps: resolved_cusps(chart, profile)?,
        aspects: chart.facts.aspects.clone(),
        structural_exclusions: exclusions(context)?,
        geometry: NatalGeometryFacts {
            convention: evidence.convention.clone(),
            house_scores: evidence.house_scores.clone(),
            rulership_chains: evidence.rulership_chains.clone(),
            essential_dignities: evidence.essential_dignities.clone(),
            accidental_dignities: evidence.accidental_dignities.clone(),
            lunar_phase: evidence.lunar_phase.clone(),
            sect: context.sect.clone(),
        },
    })
}
