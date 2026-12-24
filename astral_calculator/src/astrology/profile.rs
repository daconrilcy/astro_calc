use crate::domain::{
    CalculationProfileSnapshot, ProfileBodyClass, ProfileEndpoint, ProfileOrbRule,
    ProfileThresholds,
};
use crate::shared::error::RuntimeError;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileContext {
    Natal,
    SkyToSky,
    TransitToNatal,
}

impl ProfileContext {
    pub fn code(self) -> &'static str {
        match self {
            Self::Natal => "natal",
            Self::SkyToSky => "sky_to_sky",
            Self::TransitToNatal => "transit_to_natal",
        }
    }

    fn all() -> [Self; 3] {
        [Self::Natal, Self::SkyToSky, Self::TransitToNatal]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RuleRank(pub bool, pub i32, pub u8, pub u8);

#[derive(Debug, Clone, PartialEq)]
pub struct RuleCandidate {
    pub rule_id: i32,
    pub limit_deg: f64,
    pub reversed: bool,
    pub rank: RuleRank,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrbReason {
    RankedRule,
    NatalDefinitionFallback,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrbResolution {
    pub reference_version_id: i32,
    pub profile_id: i32,
    pub profile_code: String,
    pub context: ProfileContext,
    pub aspect_id: i32,
    pub source_id: i32,
    pub target_id: i32,
    pub limit_deg: f64,
    pub selected_rule_id: Option<i32>,
    pub fallback_definition_id: Option<i32>,
    pub reason: OrbReason,
    pub candidates: Vec<RuleCandidate>,
}

impl OrbResolution {
    pub fn contains(&self, distance_deg: f64) -> bool {
        distance_deg.is_finite() && distance_deg >= 0.0 && distance_deg <= self.limit_deg
    }
}

fn invalid(message: impl Into<String>) -> RuntimeError {
    RuntimeError::InvalidRuntimeTable(message.into())
}

fn class_matches(expected: ProfileBodyClass, actual: ProfileBodyClass) -> bool {
    use ProfileBodyClass::*;
    expected == Any
        || expected == actual
        || (expected == Planet
            && matches!(
                actual,
                Luminary | PersonalPlanet | SocialPlanet | TranspersonalPlanet
            ))
}

fn endpoint_matches(
    snapshot: &CalculationProfileSnapshot,
    endpoint: &ProfileEndpoint,
    object: i32,
) -> bool {
    let Some(&class) = snapshot.profile.body_types.get(&object) else {
        return false;
    };
    class_matches(endpoint.body_type, class)
        && endpoint.chart_object_id.is_none_or(|id| id == object)
        && endpoint.astral_point_id.is_none()
        && endpoint
            .angle_point_id
            .is_none_or(|id| snapshot.angle_objects.get(&id) == Some(&object))
}

fn rule_rank(rule: &ProfileOrbRule, context: ProfileContext) -> RuleRank {
    let endpoints = [&rule.source, &rule.target];
    let explicit = endpoints
        .iter()
        .map(|e| {
            u8::from(e.chart_object_id.is_some())
                + u8::from(e.astral_point_id.is_some())
                + u8::from(e.angle_point_id.is_some())
        })
        .sum();
    let classes = endpoints
        .iter()
        .filter(|e| e.body_type != ProfileBodyClass::Any)
        .count() as u8;
    RuleRank(
        rule.calculation_context == context.code(),
        rule.priority,
        explicit,
        classes,
    )
}

fn match_rule(
    snapshot: &CalculationProfileSnapshot,
    rule: &ProfileOrbRule,
    context: ProfileContext,
    source: i32,
    target: i32,
) -> Option<bool> {
    if rule.calculation_context != context.code() && rule.calculation_context != "any" {
        return None;
    }
    if endpoint_matches(snapshot, &rule.source, source)
        && endpoint_matches(snapshot, &rule.target, target)
    {
        return Some(false);
    }
    if context != ProfileContext::TransitToNatal
        && endpoint_matches(snapshot, &rule.source, target)
        && endpoint_matches(snapshot, &rule.target, source)
    {
        return Some(true);
    }
    None
}

pub fn resolve_orb(
    snapshot: &CalculationProfileSnapshot,
    context: ProfileContext,
    aspect_id: i32,
    source: i32,
    target: i32,
) -> Result<OrbResolution, RuntimeError> {
    if !snapshot.profile.body_types.contains_key(&source)
        || !snapshot.profile.body_types.contains_key(&target)
    {
        return Err(invalid("unknown profile endpoint"));
    }
    let aspect = snapshot
        .aspects
        .iter()
        .find(|a| a.aspect_id == aspect_id)
        .ok_or_else(|| invalid("aspect not enabled in profile"))?;
    let mut candidates = Vec::new();
    let mut seen = BTreeMap::new();
    for rule in snapshot.rules.iter().filter(|r| r.aspect_id == aspect_id) {
        if let Some(previous) = seen.insert(rule.id, rule) {
            if previous != rule {
                return Err(invalid("conflicting duplicate orb rule"));
            }
            continue;
        }
        if let Some(reversed) = match_rule(snapshot, rule, context, source, target) {
            candidates.push(RuleCandidate {
                rule_id: rule.id,
                limit_deg: rule.orb_deg,
                reversed,
                rank: rule_rank(rule, context),
            });
        }
    }
    candidates.sort_by(|a, b| b.rank.cmp(&a.rank).then(a.rule_id.cmp(&b.rule_id)));
    if candidates
        .windows(2)
        .any(|pair| pair[0].rank == pair[1].rank)
    {
        return Err(invalid("ambiguous aspect orb rules"));
    }
    let (limit_deg, selected_rule_id, fallback_definition_id) = match candidates.first() {
        Some(best) => (best.limit_deg, Some(best.rule_id), None),
        None if context == ProfileContext::Natal
            && snapshot.profile.allow_natal_definition_fallback =>
        {
            (aspect.default_orb_deg, None, Some(aspect.definition_id))
        }
        None => return Err(invalid("missing aspect orb rule")),
    };
    Ok(OrbResolution {
        reference_version_id: snapshot.profile.reference_version_id,
        profile_id: snapshot.profile.id,
        profile_code: snapshot.profile.code.clone(),
        context,
        aspect_id,
        source_id: source,
        target_id: target,
        limit_deg,
        selected_rule_id,
        fallback_definition_id,
        candidates,
        reason: if selected_rule_id.is_some() {
            OrbReason::RankedRule
        } else {
            OrbReason::NatalDefinitionFallback
        },
    })
}

fn valid_thresholds(t: &ProfileThresholds, specific: bool) -> bool {
    t.strong_ratio > 0.0
        && t.strong_ratio < t.moderate_ratio
        && t.moderate_ratio < t.weak_ratio
        && t.weak_ratio <= 1.0
        && (!specific || t.exact_orb_deg.is_some_and(|v| v.is_finite() && v > 0.0))
}

fn valid_bodies(snapshot: &CalculationProfileSnapshot) -> bool {
    use ProfileBodyClass::*;
    let bodies = &snapshot.profile.body_types;
    bodies.len() == 14
        && bodies.values().filter(|&&c| c == Angle).count() == 4
        && bodies
            .values()
            .filter(|&&c| {
                matches!(
                    c,
                    Luminary | PersonalPlanet | SocialPlanet | TranspersonalPlanet
                )
            })
            .count()
            == 10
        && snapshot.angle_objects.len() == 4
        && snapshot
            .angle_objects
            .values()
            .all(|id| bodies.get(id) == Some(&Angle))
}

fn has_family(
    snapshot: &CalculationProfileSnapshot,
    aspect: i32,
    context: &str,
    a: ProfileBodyClass,
    b: ProfileBodyClass,
) -> bool {
    let matches = |x: &ProfileEndpoint, y: &ProfileEndpoint| {
        x.body_type == a
            && y.body_type == b
            && [x, y].iter().all(|e| {
                e.chart_object_id.is_none()
                    && e.astral_point_id.is_none()
                    && e.angle_point_id.is_none()
            })
    };
    snapshot.rules.iter().any(|r| {
        r.aspect_id == aspect
            && r.calculation_context == context
            && (matches(&r.source, &r.target)
                || (context == "natal" && matches(&r.target, &r.source)))
    })
}

fn validate_shape(snapshot: &CalculationProfileSnapshot) -> Result<(), RuntimeError> {
    let signs: BTreeSet<_> = snapshot.signs.iter().map(|s| s.id).collect();
    let rulers: BTreeSet<_> = snapshot.domiciles.iter().map(|r| r.sign_id).collect();
    let aspects: BTreeSet<_> = snapshot.aspects.iter().map(|a| a.aspect_id).collect();
    if signs.len() != 12
        || snapshot.signs.len() != 12
        || rulers != signs
        || snapshot.domiciles.len() != 12
        || snapshot.domiciles.iter().any(|r| {
            !snapshot
                .profile
                .body_types
                .get(&r.chart_object_id)
                .is_some_and(|c| class_matches(ProfileBodyClass::Planet, *c))
        })
        || !valid_bodies(snapshot)
        || aspects.len() != 5
        || snapshot.aspects.len() != 5
        || !snapshot.profile.phase_exact_deg.is_finite()
        || snapshot.profile.phase_exact_deg <= 0.0
        || snapshot.profile.phase_exact_deg > 180.0
        || !snapshot.profile.station_deg_per_day.is_finite()
        || snapshot.profile.station_deg_per_day <= 0.0
        || snapshot.profile.max_civil_window_seconds <= 0
        || !valid_thresholds(&snapshot.profile.intensity_thresholds, false)
    {
        return Err(invalid("incomplete calculation profile"));
    }
    Ok(())
}

fn validate_aspects(snapshot: &CalculationProfileSnapshot) -> Result<(), RuntimeError> {
    use ProfileBodyClass::*;
    for aspect in &snapshot.aspects {
        if !aspect.default_orb_deg.is_finite()
            || aspect.default_orb_deg <= 0.0
            || !valid_thresholds(&aspect.intensity_thresholds, true)
        {
            return Err(invalid("invalid aspect thresholds"));
        }
        for (context, a, b) in [
            ("natal", Luminary, Any),
            ("natal", Angle, Any),
            ("natal", TranspersonalPlanet, TranspersonalPlanet),
            ("transit_to_natal", Any, Luminary),
            ("transit_to_natal", Any, Angle),
            ("transit_to_natal", Any, Any),
            ("sky_to_sky", Any, Any),
        ] {
            if !has_family(snapshot, aspect.aspect_id, context, a, b) {
                return Err(invalid("missing mandatory orb rule family"));
            }
        }
        for &source in snapshot.profile.body_types.keys() {
            for &target in snapshot.profile.body_types.keys() {
                for context in ProfileContext::all() {
                    resolve_orb(snapshot, context, aspect.aspect_id, source, target)?;
                }
            }
        }
    }
    Ok(())
}

fn validate_rules(snapshot: &CalculationProfileSnapshot) -> Result<(), RuntimeError> {
    let aspects: BTreeSet<_> = snapshot.aspects.iter().map(|a| a.aspect_id).collect();
    let mut ids = BTreeMap::new();
    for rule in &snapshot.rules {
        if let Some(previous) = ids.insert(rule.id, rule) {
            if previous != rule {
                return Err(invalid("conflicting duplicate orb rule"));
            }
        }
    }
    if snapshot.rules.iter().any(|r| {
        !aspects.contains(&r.aspect_id)
            || !r.orb_deg.is_finite()
            || r.orb_deg <= 0.0
            || r.orb_deg > 180.0
            || r.priority < 0
            || !matches!(
                r.calculation_context.as_str(),
                "natal" | "sky_to_sky" | "transit_to_natal" | "any"
            )
            || r.source.astral_point_id.is_some()
            || r.target.astral_point_id.is_some()
    }) {
        return Err(invalid("invalid orb rule"));
    }
    Ok(())
}

pub fn validate_profile(snapshot: &CalculationProfileSnapshot) -> Result<(), RuntimeError> {
    validate_shape(snapshot)?;
    validate_rules(snapshot)?;
    validate_aspects(snapshot)
}
