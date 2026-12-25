//! Détection des aspects à partir de positions déjà calculées.

use serde_json::json;

use crate::astrology::angles::shortest_angular_distance;
use crate::astrology::profile::{resolve_orb, OrbResolution, ProfileContext};
use crate::domain::{AspectDefinition, AspectFact, CalculationProfileSnapshot, ObjectPositionFact};
use crate::shared::error::RuntimeError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AspectPhase {
    Exact,
    Applying,
    Separating,
    Indeterminate,
}

impl AspectPhase {
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "exact" => Some(Self::Exact),
            "applying" => Some(Self::Applying),
            "separating" => Some(Self::Separating),
            "indeterminate" => Some(Self::Indeterminate),
            _ => None,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Exact => "exact",
            Self::Applying => "applying",
            Self::Separating => "separating",
            Self::Indeterminate => "indeterminate",
        }
    }

    pub fn is_applying(self) -> Option<bool> {
        match self {
            Self::Applying => Some(true),
            Self::Separating => Some(false),
            Self::Exact | Self::Indeterminate => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AspectPhaseMeasurement {
    pub orb_deg: f64,
    pub phase: AspectPhase,
}

impl AspectPhaseMeasurement {
    pub fn is_applying(self) -> Option<bool> {
        self.phase.is_applying()
    }
}

fn signed_angle(degrees: f64) -> f64 {
    let remainder = degrees % 360.0;
    if remainder >= 180.0 {
        remainder - 360.0
    } else if remainder < -180.0 {
        remainder + 360.0
    } else {
        remainder
    }
}

/// Mesure la dérivée instantanée de la distance à la branche la plus proche.
pub fn aspect_phase(
    source_lon: f64,
    source_speed: Option<f64>,
    target_lon: f64,
    target_speed: Option<f64>,
    angle: f64,
    exact_threshold: f64,
) -> AspectPhaseMeasurement {
    if !source_lon.is_finite()
        || !target_lon.is_finite()
        || !angle.is_finite()
        || !(0.0..=180.0).contains(&angle)
        || !exact_threshold.is_finite()
        || exact_threshold < 0.0
    {
        return AspectPhaseMeasurement {
            orb_deg: f64::NAN,
            phase: AspectPhase::Indeterminate,
        };
    }
    let delta = signed_angle(target_lon - source_lon);
    let positive = signed_angle(delta - angle);
    let negative = signed_angle(delta + angle);
    let residual = if positive.abs() <= negative.abs() {
        positive
    } else {
        negative
    };
    let orb_deg = residual.abs();
    let phase = if orb_deg <= exact_threshold {
        AspectPhase::Exact
    } else if (positive.abs() == negative.abs() && angle != 0.0 && angle != 180.0)
        || orb_deg == 180.0
    {
        AspectPhase::Indeterminate
    } else {
        match (source_speed, target_speed) {
            (Some(source), Some(target))
                if source.is_finite()
                    && target.is_finite()
                    && (target - source).is_finite()
                    && target != source =>
            {
                let change = residual * (target - source).signum();
                if change < 0.0 {
                    AspectPhase::Applying
                } else if change > 0.0 {
                    AspectPhase::Separating
                } else {
                    AspectPhase::Indeterminate
                }
            }
            _ => AspectPhase::Indeterminate,
        }
    };
    AspectPhaseMeasurement { orb_deg, phase }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfiledAspectMatch {
    pub source_id: i32,
    pub target_id: i32,
    pub aspect_id: i32,
    pub measurement: AspectPhaseMeasurement,
    pub orb: OrbResolution,
}

fn profile_pair(
    source: &ObjectPositionFact,
    target: &ObjectPositionFact,
    snapshot: &CalculationProfileSnapshot,
    context: ProfileContext,
) -> Result<Vec<ProfiledAspectMatch>, RuntimeError> {
    let mut matches = Vec::new();
    for aspect in &snapshot.aspects {
        if context != ProfileContext::TransitToNatal
            && is_structural_axis_aspect(source, target, &aspect.code)
        {
            continue;
        }
        let orb = resolve_orb(
            snapshot,
            context,
            aspect.aspect_id,
            source.chart_object_id,
            target.chart_object_id,
        )?;
        let measurement = if context == ProfileContext::TransitToNatal {
            crate::astrology::transits::transit_aspect_phase(
                source,
                target,
                aspect.angle,
                snapshot.profile.phase_exact_deg,
            )
        } else {
            aspect_phase(
                source.longitude_deg,
                source.apparent_speed_deg_per_day,
                target.longitude_deg,
                target.apparent_speed_deg_per_day,
                aspect.angle,
                snapshot.profile.phase_exact_deg,
            )
        };
        if orb.contains(measurement.orb_deg) {
            matches.push(ProfiledAspectMatch {
                source_id: source.chart_object_id,
                target_id: target.chart_object_id,
                aspect_id: aspect.aspect_id,
                measurement,
                orb,
            });
        }
    }
    Ok(matches)
}

/// Détecte les paires non orientées du thème ou du ciel.
pub fn detect_profile_aspects(
    positions: &[ObjectPositionFact],
    snapshot: &CalculationProfileSnapshot,
    context: ProfileContext,
) -> Result<Vec<ProfiledAspectMatch>, RuntimeError> {
    if context == ProfileContext::TransitToNatal {
        return Err(RuntimeError::InvalidRuntimeTable(
            "transit requires separate natal targets".into(),
        ));
    }
    let mut matches = Vec::new();
    for (index, left) in positions.iter().enumerate() {
        for right in &positions[index + 1..] {
            let (source, target) = canonical_pair(left, right);
            matches.extend(profile_pair(source, target, snapshot, context)?);
        }
    }
    Ok(matches)
}

/// Détecte les transits orientés vers des positions natales fixes.
pub fn detect_profile_transit_aspects(
    transits: &[ObjectPositionFact],
    natal_positions: &[ObjectPositionFact],
    snapshot: &CalculationProfileSnapshot,
) -> Result<Vec<ProfiledAspectMatch>, RuntimeError> {
    let mut matches = Vec::new();
    for source in transits {
        for target in natal_positions {
            matches.extend(profile_pair(
                source,
                target,
                snapshot,
                ProfileContext::TransitToNatal,
            )?);
        }
    }
    Ok(matches)
}

/// Retourne l'orbe effectivement exploitable pour un aspect en respectant les
/// bornes définies dans le référentiel.
pub fn canonical_aspect_orb_deg(aspect: &AspectDefinition) -> Option<f64> {
    let max = aspect.max_default_orb_deg;
    aspect
        .default_orb_deg
        .filter(|orb| orb.is_finite() && *orb > 0.0 && max.is_finite() && max > 0.0 && *orb <= max)
}

/// Produit les faits d'aspect entre chaque paire d'objets compatible avec les
/// définitions de référence.
pub fn detect_aspects(
    positions: &[ObjectPositionFact],
    aspect_definitions: &[AspectDefinition],
) -> Vec<AspectFact> {
    let aspect_defs: Vec<&AspectDefinition> = aspect_definitions.iter().collect();
    let mut facts = Vec::new();

    for left_index in 0..positions.len() {
        for right_index in (left_index + 1)..positions.len() {
            let left = &positions[left_index];
            let right = &positions[right_index];
            let separation = shortest_angular_distance(left.longitude_deg, right.longitude_deg);

            for aspect in &aspect_defs {
                if is_structural_axis_aspect(left, right, &aspect.code) {
                    continue;
                }

                let Some(orb_limit) = canonical_aspect_orb_deg(aspect) else {
                    continue;
                };
                let orb = (separation - aspect.angle).abs();
                if orb > orb_limit {
                    continue;
                }

                let (source, target) = canonical_pair(left, right);
                let measurement = aspect_phase(
                    left.longitude_deg,
                    left.apparent_speed_deg_per_day,
                    right.longitude_deg,
                    right.apparent_speed_deg_per_day,
                    aspect.angle,
                    0.1,
                );
                facts.push(AspectFact {
                    source_chart_object_id: source.chart_object_id,
                    source_object_code: source.object_code.clone(),
                    source_object_name: source.object_name.clone(),
                    target_chart_object_id: target.chart_object_id,
                    target_object_code: target.object_code.clone(),
                    target_object_name: target.object_name.clone(),
                    aspect_id: aspect.id,
                    aspect_code: aspect.code.clone(),
                    aspect_name: aspect.name.clone(),
                    aspect_family: aspect.family.clone(),
                    orb_deg: round4(orb),
                    phase_state: measurement.phase.code().to_string(),
                    is_applying: measurement.is_applying(),
                    is_exact: measurement.phase == AspectPhase::Exact,
                    strength_score: Some(round4((1.0 - (orb / orb_limit)).max(0.0))),
                    primary_valence: None,
                    intensity_modifier: None,
                    secondary_effect: None,
                    valence_family: None,
                    valence_is_tonal: None,
                    valence_is_intensity_modifier: None,
                    calculation_notes_json: Some(json!({
                        "aspect_code": aspect.code,
                        "aspect_name": aspect.name,
                        "exact_angle_deg": aspect.angle,
                        "separation_deg": round4(separation),
                        "orb_limit_deg": orb_limit
                    })),
                });
            }
        }
    }

    facts
}

/// Rend l'ordre source/cible stable pour éviter les doublons selon l'ordre
/// d'entrée des positions.
fn canonical_pair<'a>(
    left: &'a ObjectPositionFact,
    right: &'a ObjectPositionFact,
) -> (&'a ObjectPositionFact, &'a ObjectPositionFact) {
    if left.chart_object_id <= right.chart_object_id {
        (left, right)
    } else {
        (right, left)
    }
}

/// Ignore les oppositions structurelles ASC/DSC et MC/IC, déjà portées par les
/// axes natifs du thème.
fn is_structural_axis_aspect(
    left: &ObjectPositionFact,
    right: &ObjectPositionFact,
    aspect_code: &str,
) -> bool {
    if aspect_code != "opposition" {
        return false;
    }

    let Some(left_opposite_code) = angle_context_str(left, "opposite_angle_code") else {
        return false;
    };
    let Some(right_opposite_code) = angle_context_str(right, "opposite_angle_code") else {
        return false;
    };

    left_opposite_code == angle_identity_code(right)
        && right_opposite_code == angle_identity_code(left)
        && angle_context_str(left, "axis").is_some()
        && angle_context_str(left, "axis") == angle_context_str(right, "axis")
}

/// Utilise le code d'angle enrichi quand il existe, sinon le code objet.
fn angle_identity_code(position: &ObjectPositionFact) -> String {
    angle_context_str(position, "angle_point_code").unwrap_or_else(|| position.object_code.clone())
}

/// Lit une chaîne du bloc `angle_context` si ce contexte a été injecté.
fn angle_context_str(position: &ObjectPositionFact, key: &str) -> Option<String> {
    use serde::Deserialize;
    let value = position.facts_json.as_ref()?.get("angle_context")?;
    let context = crate::domain::AngleContext::deserialize(value).ok()?;
    match key {
        "angle_point_code" => context.angle_point_code,
        "short_label" => context.short_label,
        "full_name" => context.full_name,
        "axis" => context.axis,
        "opposite_angle_code" => context.opposite_angle_code,
        _ => None,
    }
}

/// Uniformise les degrés stockés dans les faits à quatre décimales.
fn round4(value: f64) -> f64 {
    (value * 10_000.0).round() / 10_000.0
}

fn profile_measurement_notes(
    matched: &ProfiledAspectMatch,
    profile: &CalculationProfileSnapshot,
    selected: &crate::domain::ProfileAspect,
) -> serde_json::Value {
    use crate::astrology::profile::OrbReason;
    let reason = match matched.orb.reason {
        OrbReason::RankedRule => "ranked_rule",
        OrbReason::NatalDefinitionFallback => "natal_definition_fallback",
    };
    let candidates: Vec<_> = matched.orb.candidates.iter().map(|candidate| {
        json!({
            "rule_id": candidate.rule_id,
            "limit_deg": candidate.limit_deg,
            "reversed": candidate.reversed,
            "rank": [candidate.rank.0 as i32, candidate.rank.1, candidate.rank.2 as i32, candidate.rank.3 as i32]
        })
    }).collect();
    json!({
        "reference_version_id": matched.orb.reference_version_id,
        "reference_version": profile.version,
        "profile_id": matched.orb.profile_id,
        "profile_code": matched.orb.profile_code,
        "context": matched.orb.context.code(),
        "orb_limit_deg": matched.orb.limit_deg,
        "selected_rule_id": matched.orb.selected_rule_id,
        "fallback_definition_id": matched.orb.fallback_definition_id,
        "orb_reason": reason,
        "orb_candidates": candidates,
        "exact_angle_deg": selected.angle,
        "phase_exact_deg": profile.profile.phase_exact_deg,
        "station_deg_per_day": profile.profile.station_deg_per_day,
        "intensity_thresholds": {
            "exact_orb_deg": selected.intensity_thresholds.exact_orb_deg,
            "strong_ratio": selected.intensity_thresholds.strong_ratio,
            "moderate_ratio": selected.intensity_thresholds.moderate_ratio,
            "weak_ratio": selected.intensity_thresholds.weak_ratio
        }
    })
}

/// Vérifie que les faits couvrent exactement la sélection du profil et ses mesures.
pub fn validate_natal_aspect_facts(
    positions: &[ObjectPositionFact],
    facts: &[AspectFact],
    profile: &CalculationProfileSnapshot,
) -> Result<(), RuntimeError> {
    let invalid = || RuntimeError::InvalidRuntimeTable("inconsistent profiled aspect facts".into());
    let expected = detect_profile_aspects(positions, profile, ProfileContext::Natal)?;
    if facts.len() != expected.len() {
        return Err(invalid());
    }
    let mut by_key = std::collections::HashMap::new();
    for fact in facts {
        let key = (
            fact.source_chart_object_id,
            fact.target_chart_object_id,
            fact.aspect_id,
        );
        if by_key.insert(key, fact).is_some() {
            return Err(invalid());
        }
    }
    for matched in expected {
        let fact = by_key
            .get(&(matched.source_id, matched.target_id, matched.aspect_id))
            .ok_or_else(invalid)?;
        let source = positions
            .iter()
            .find(|p| p.chart_object_id == matched.source_id)
            .ok_or_else(invalid)?;
        let target = positions
            .iter()
            .find(|p| p.chart_object_id == matched.target_id)
            .ok_or_else(invalid)?;
        let aspect = profile
            .aspects
            .iter()
            .find(|a| a.aspect_id == matched.aspect_id)
            .ok_or_else(invalid)?;
        let measure = matched.measurement;
        let strength = (1.0 - measure.orb_deg / matched.orb.limit_deg).max(0.0);
        if fact.source_object_code != source.object_code
            || fact.source_object_name != source.object_name
            || fact.target_object_code != target.object_code
            || fact.target_object_name != target.object_name
            || fact.aspect_code != aspect.code
            || fact.orb_deg != measure.orb_deg
            || fact.phase_state != measure.phase.code()
            || fact.is_applying != measure.is_applying()
            || fact.is_exact != (measure.phase == AspectPhase::Exact)
            || fact.strength_score != Some(strength)
            || fact.calculation_notes_json.as_ref()
                != Some(&profile_measurement_notes(&matched, profile, aspect))
        {
            return Err(invalid());
        }
    }
    Ok(())
}

pub fn profile_aspect_facts(
    positions: &[ObjectPositionFact],
    definitions: &[AspectDefinition],
    profile: &CalculationProfileSnapshot,
    context: ProfileContext,
) -> Result<Vec<AspectFact>, RuntimeError> {
    detect_profile_aspects(positions, profile, context)?
        .into_iter()
        .map(|matched| profile_aspect_fact(positions, definitions, profile, matched))
        .collect()
}

fn profile_aspect_fact(
    positions: &[ObjectPositionFact],
    definitions: &[AspectDefinition],
    profile: &CalculationProfileSnapshot,
    matched: ProfiledAspectMatch,
) -> Result<AspectFact, RuntimeError> {
    let position = |id| {
        positions
            .iter()
            .find(|p| p.chart_object_id == id)
            .ok_or_else(|| RuntimeError::InvalidRuntimeTable("missing aspect endpoint".into()))
    };
    let source = position(matched.source_id)?;
    let target = position(matched.target_id)?;
    let definition = definitions
        .iter()
        .find(|a| a.id == matched.aspect_id)
        .ok_or_else(|| RuntimeError::InvalidRuntimeTable("missing aspect definition".into()))?;
    let selected = profile
        .aspects
        .iter()
        .find(|a| a.aspect_id == matched.aspect_id)
        .ok_or_else(|| RuntimeError::InvalidRuntimeTable("missing profile aspect".into()))?;
    if definition.code != selected.code || definition.angle != selected.angle {
        return Err(RuntimeError::InvalidRuntimeTable(
            "inconsistent profile aspect definition".into(),
        ));
    }
    let notes = profile_measurement_notes(&matched, profile, selected);
    Ok(AspectFact {
        source_chart_object_id: source.chart_object_id,
        source_object_code: source.object_code.clone(),
        source_object_name: source.object_name.clone(),
        target_chart_object_id: target.chart_object_id,
        target_object_code: target.object_code.clone(),
        target_object_name: target.object_name.clone(),
        aspect_id: definition.id,
        aspect_code: definition.code.clone(),
        aspect_name: definition.name.clone(),
        aspect_family: definition.family.clone(),
        orb_deg: matched.measurement.orb_deg,
        phase_state: matched.measurement.phase.code().into(),
        is_applying: matched.measurement.is_applying(),
        is_exact: matched.measurement.phase == AspectPhase::Exact,
        strength_score: Some((1.0 - matched.measurement.orb_deg / matched.orb.limit_deg).max(0.0)),
        primary_valence: None,
        intensity_modifier: None,
        secondary_effect: None,
        valence_family: None,
        valence_is_tonal: None,
        valence_is_intensity_modifier: None,
        calculation_notes_json: Some(notes),
    })
}
