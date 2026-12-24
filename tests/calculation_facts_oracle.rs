use std::collections::BTreeMap;

use astral_calculator::astrology::profile::ProfileContext;
use astral_calculator::domain::{CalculationProfileSnapshot, ProfileBodyClass, ProfileEndpoint};
use serde_json::Value;

fn endpoint_matches(
    profile: &CalculationProfileSnapshot,
    endpoint: &ProfileEndpoint,
    id: i32,
) -> bool {
    use ProfileBodyClass::*;
    let class = profile.profile.body_types[&id];
    let class_matches = endpoint.body_type == Any
        || endpoint.body_type == class
        || (endpoint.body_type == Planet
            && matches!(
                class,
                Luminary | PersonalPlanet | SocialPlanet | TranspersonalPlanet
            ));
    class_matches
        && endpoint.chart_object_id.is_none_or(|value| value == id)
        && endpoint.astral_point_id.is_none()
        && endpoint
            .angle_point_id
            .is_none_or(|value| profile.angle_objects.get(&value) == Some(&id))
}

fn oracle_rule(
    profile: &CalculationProfileSnapshot,
    context: ProfileContext,
    aspect: i32,
    source: i32,
    target: i32,
) -> Option<(i32, f64)> {
    let mut candidates = Vec::new();
    for rule in &profile.rules {
        if rule.aspect_id != aspect
            || (rule.calculation_context != context.code() && rule.calculation_context != "any")
        {
            continue;
        }
        let direct = endpoint_matches(profile, &rule.source, source)
            && endpoint_matches(profile, &rule.target, target);
        let reverse = context != ProfileContext::TransitToNatal
            && endpoint_matches(profile, &rule.source, target)
            && endpoint_matches(profile, &rule.target, source);
        if !direct && !reverse {
            continue;
        }
        let endpoints = [&rule.source, &rule.target];
        let explicit = endpoints
            .iter()
            .map(|e| {
                usize::from(e.chart_object_id.is_some())
                    + usize::from(e.astral_point_id.is_some())
                    + usize::from(e.angle_point_id.is_some())
            })
            .sum::<usize>();
        let classes = endpoints
            .iter()
            .filter(|e| e.body_type != ProfileBodyClass::Any)
            .count();
        candidates.push((
            (
                rule.calculation_context == context.code(),
                rule.priority,
                explicit,
                classes,
            ),
            rule.id,
            rule.orb_deg,
        ));
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    assert!(candidates.len() < 2 || candidates[0].0 != candidates[1].0);
    candidates.first().map(|(_, id, limit)| (*id, *limit))
}

pub(super) fn assert_aspects(facts: &Value, profile: &CalculationProfileSnapshot) {
    let positions = facts["positions"].as_array().unwrap();
    let exclusions = facts["structural_exclusions"].as_array().unwrap();
    let mut expected = BTreeMap::new();
    for (index, a) in positions.iter().enumerate() {
        for b in &positions[index + 1..] {
            let id = |p: &Value| p["chart_object_id"].as_i64().unwrap() as i32;
            let (source, target) = (id(a), id(b));
            if exclusions.iter().any(|pair| {
                let x = pair[0].as_i64().unwrap() as i32;
                let y = pair[1].as_i64().unwrap() as i32;
                (source == x && target == y) || (source == y && target == x)
            }) {
                continue;
            }
            let longitude = |p: &Value| p["longitude_deg"].as_f64().unwrap();
            let separation =
                ((longitude(a) - longitude(b) + 180.0).rem_euclid(360.0) - 180.0).abs();
            for aspect in &profile.aspects {
                let (rule, limit) = oracle_rule(
                    profile,
                    ProfileContext::Natal,
                    aspect.aspect_id,
                    source,
                    target,
                )
                .map_or((None, aspect.default_orb_deg), |(id, limit)| {
                    (Some(id), limit)
                });
                let orb = (separation - aspect.angle).abs();
                if orb <= limit {
                    let key = (source.min(target), source.max(target), aspect.aspect_id);
                    assert!(expected.insert(key, (orb, limit, rule)).is_none());
                }
            }
        }
    }
    let mut actual = BTreeMap::new();
    for aspect in facts["aspects"].as_array().unwrap() {
        let source = aspect["source_chart_object_id"].as_i64().unwrap() as i32;
        let target = aspect["target_chart_object_id"].as_i64().unwrap() as i32;
        let id = aspect["aspect_id"].as_i64().unwrap() as i32;
        let key = (source.min(target), source.max(target), id);
        let (orb, limit, rule) = expected.get(&key).expect("unexpected aspect");
        assert!(actual.insert(key, ()).is_none());
        let notes = &aspect["calculation_notes_json"];
        assert_eq!(notes["selected_rule_id"].as_i64(), rule.map(i64::from));
        assert_eq!(notes["orb_limit_deg"], *limit);
        let measured = aspect["orb_deg"].as_f64().unwrap();
        assert!((measured - orb).abs() <= 0.000050001);
    }
    assert_eq!(
        actual.keys().collect::<Vec<_>>(),
        expected.keys().collect::<Vec<_>>()
    );
}
