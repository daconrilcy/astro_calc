use super::oracle::Samples;
use super::support::{matrix, Setup};
use astral_calculator::astrology::aspects::{
    detect_profile_aspects, detect_profile_transit_aspects,
};
use astral_calculator::astrology::ephemeris::EphemerisEngine;
use astral_calculator::astrology::profile::ProfileContext;
use astral_calculator::domain::{
    CalculationProfileSnapshot, ObjectPositionFact, ProfileBodyClass, ProfileEndpoint,
};
use std::collections::BTreeMap;

type Key = (i32, i32, i32);
type Rules = BTreeMap<Key, (f64, Option<i32>)>;

fn endpoint_matches(e: &ProfileEndpoint, id: i32, p: &CalculationProfileSnapshot) -> bool {
    use ProfileBodyClass::*;
    let Some(&class) = p.profile.body_types.get(&id) else {
        return false;
    };
    let class_ok = e.body_type == Any
        || e.body_type == class
        || (e.body_type == Planet
            && matches!(
                class,
                Luminary | PersonalPlanet | SocialPlanet | TranspersonalPlanet
            ));
    class_ok
        && e.chart_object_id.is_none_or(|v| v == id)
        && e.astral_point_id.is_none()
        && e.angle_point_id
            .is_none_or(|v| p.angle_objects.get(&v) == Some(&id))
}

fn independent_limit(
    p: &CalculationProfileSnapshot,
    context: ProfileContext,
    aspect: i32,
    a: i32,
    b: i32,
) -> (f64, Option<i32>) {
    let code = match context {
        ProfileContext::Natal => "natal",
        ProfileContext::SkyToSky => "sky_to_sky",
        ProfileContext::TransitToNatal => "transit_to_natal",
    };
    let mut ranked = Vec::new();
    for r in p.rules.iter().filter(|r| {
        r.aspect_id == aspect && (r.calculation_context == code || r.calculation_context == "any")
    }) {
        let direct = endpoint_matches(&r.source, a, p) && endpoint_matches(&r.target, b, p);
        let reverse = context != ProfileContext::TransitToNatal
            && endpoint_matches(&r.source, b, p)
            && endpoint_matches(&r.target, a, p);
        if !direct && !reverse {
            continue;
        }
        let ends = [&r.source, &r.target];
        let explicit = ends
            .iter()
            .map(|e| {
                usize::from(e.chart_object_id.is_some())
                    + usize::from(e.astral_point_id.is_some())
                    + usize::from(e.angle_point_id.is_some())
            })
            .sum::<usize>();
        let classes = ends
            .iter()
            .filter(|e| e.body_type != ProfileBodyClass::Any)
            .count();
        ranked.push((
            (r.calculation_context == code, r.priority, explicit, classes),
            r.id,
            r.orb_deg,
        ));
    }
    ranked.sort_by(|a, b| b.0.cmp(&a.0));
    assert!(
        ranked.windows(2).all(|w| w[0].0 != w[1].0),
        "ambiguous oracle rules"
    );
    if let Some((_, id, limit)) = ranked.first() {
        return (*limit, Some(*id));
    }
    assert!(context == ProfileContext::Natal && p.profile.allow_natal_definition_fallback);
    (
        p.aspects
            .iter()
            .find(|a| a.aspect_id == aspect)
            .unwrap()
            .default_orb_deg,
        None,
    )
}

fn excluded(a: &str, b: &str, aspect: &str) -> bool {
    aspect == "opposition"
        && matches!(
            (a, b),
            ("ascendant", "descendant") | ("descendant", "ascendant") | ("mc", "ic") | ("ic", "mc")
        )
}

fn independent_orb(a: f64, b: f64, angle: f64) -> f64 {
    let d = ((a - b + 180.0).rem_euclid(360.0) - 180.0).abs();
    (d - angle).abs()
}

fn expected_pairs(
    left: &[ObjectPositionFact],
    right: &[ObjectPositionFact],
    p: &CalculationProfileSnapshot,
    context: ProfileContext,
) -> Rules {
    let mut expected = BTreeMap::new();
    for a in left {
        for b in right {
            if context != ProfileContext::TransitToNatal && a.chart_object_id >= b.chart_object_id {
                continue;
            }
            for aspect in &p.aspects {
                if context != ProfileContext::TransitToNatal
                    && excluded(&a.object_code, &b.object_code, &aspect.code)
                {
                    continue;
                }
                let (limit, rule) = independent_limit(
                    p,
                    context,
                    aspect.aspect_id,
                    a.chart_object_id,
                    b.chart_object_id,
                );
                if independent_orb(a.longitude_deg, b.longitude_deg, aspect.angle) <= limit {
                    assert!(expected
                        .insert(
                            (a.chart_object_id, b.chart_object_id, aspect.aspect_id),
                            (limit, rule)
                        )
                        .is_none());
                }
            }
        }
    }
    expected
}

fn assert_matches(
    actual: Vec<astral_calculator::astrology::aspects::ProfiledAspectMatch>,
    expected: Rules,
) {
    let mut found = BTreeMap::new();
    for m in actual {
        assert!(
            found
                .insert(
                    (m.source_id, m.target_id, m.aspect_id),
                    (m.orb.limit_deg, m.orb.selected_rule_id)
                )
                .is_none(),
            "duplicate aspect"
        );
    }
    assert_eq!(found, expected);
}

#[tokio::test]
async fn all_cases_match_independent_profile_sets_and_geometry_modes() {
    let setup = Setup::new().await;
    for case in matrix() {
        let input = setup.input(&case).await;
        let samples = Samples::new(&setup, case.instant());
        for profile in &setup.profiles {
            for house in [Some(&setup.context.house_system), None] {
                let chart = setup
                    .engine
                    .calculate_profile_chart(
                        &input,
                        &setup.context.chart_objects,
                        &setup.context.aspect_definitions,
                        house,
                        &setup.context.references,
                        profile,
                        ProfileContext::Natal,
                    )
                    .unwrap();
                assert_eq!(
                    chart.positions.len(),
                    if house.is_some() { 14 } else { 10 },
                    "{}",
                    case.code
                );
                assert_eq!(
                    chart.house_cusps.len(),
                    if house.is_some() { 12 } else { 0 }
                );
                samples.check_chart(&chart, profile);
                let expected = expected_pairs(
                    &chart.positions,
                    &chart.positions,
                    profile,
                    ProfileContext::Natal,
                );
                let mut reversed = chart.positions.clone();
                reversed.reverse();
                let natal =
                    detect_profile_aspects(&chart.positions, profile, ProfileContext::Natal)
                        .unwrap();
                samples.check_matches(&natal, &chart.positions, &chart.positions, profile, false);
                assert_matches(natal, expected.clone());
                assert_matches(
                    detect_profile_aspects(&reversed, profile, ProfileContext::Natal).unwrap(),
                    expected.clone(),
                );
                let actual: BTreeMap<_, _> = chart
                    .aspects
                    .iter()
                    .map(|a| {
                        (
                            (
                                a.source_chart_object_id,
                                a.target_chart_object_id,
                                a.aspect_id,
                            ),
                            (),
                        )
                    })
                    .collect();
                assert_eq!(actual.len(), chart.aspects.len());
                assert_eq!(
                    actual.keys().collect::<Vec<_>>(),
                    expected.keys().collect::<Vec<_>>(),
                    "{} {}",
                    case.code,
                    profile.profile.code
                );
                let sky = expected_pairs(
                    &chart.positions,
                    &chart.positions,
                    profile,
                    ProfileContext::SkyToSky,
                );
                let sky_matches =
                    detect_profile_aspects(&chart.positions, profile, ProfileContext::SkyToSky)
                        .unwrap();
                samples.check_matches(
                    &sky_matches,
                    &chart.positions,
                    &chart.positions,
                    profile,
                    false,
                );
                assert_matches(sky_matches, sky);
            }
        }
    }
}

#[tokio::test]
async fn transits_are_oriented_and_natal_targets_are_fixed() {
    let setup = Setup::new().await;
    let cases = matrix();
    let natal = setup.chart(&setup.input(&cases[1]).await);
    let transit = setup.chart(&setup.input(&cases[2]).await);
    let samples = Samples::new(&setup, cases[2].instant());
    for p in &setup.profiles {
        let expected = expected_pairs(
            &transit.positions,
            &natal.positions,
            p,
            ProfileContext::TransitToNatal,
        );
        let actual =
            detect_profile_transit_aspects(&transit.positions, &natal.positions, p).unwrap();
        samples.check_matches(&actual, &transit.positions, &natal.positions, p, true);
        for m in &actual {
            let a = transit
                .positions
                .iter()
                .find(|x| x.chart_object_id == m.source_id)
                .unwrap();
            let b = natal
                .positions
                .iter()
                .find(|x| x.chart_object_id == m.target_id)
                .unwrap();
            let aspect = p
                .aspects
                .iter()
                .find(|x| x.aspect_id == m.aspect_id)
                .unwrap();
            let fixed = astral_calculator::astrology::aspects::aspect_phase(
                a.longitude_deg,
                a.apparent_speed_deg_per_day,
                b.longitude_deg,
                Some(0.0),
                aspect.angle,
                p.profile.phase_exact_deg,
            );
            assert_eq!(m.measurement, fixed);
        }
        assert_matches(actual, expected);
    }
}

#[tokio::test]
async fn versioned_thresholds_reach_both_chart_modes() {
    let setup = Setup::new().await;
    let case = matrix().into_iter().find(|c| c.code == "B").unwrap();
    let input = setup.input(&case).await;
    // Deliberately divergent copies of the published snapshots, with identical positions.
    let mut narrow = setup.profiles[0].clone();
    let mut wide = setup.profiles[1].clone();
    narrow.profile.phase_exact_deg = 0.000001;
    narrow.profile.station_deg_per_day = 0.000001;
    wide.profile.phase_exact_deg = 9.0;
    wide.profile.station_deg_per_day = 100.0;
    let stationary = setup
        .context
        .references
        .motion_states
        .iter()
        .find(|m| m.code == "stationary")
        .unwrap()
        .id;
    for house in [Some(&setup.context.house_system), None] {
        let calculate = |p: &CalculationProfileSnapshot| {
            setup
                .engine
                .calculate_profile_chart(
                    &input,
                    &setup.context.chart_objects,
                    &setup.context.aspect_definitions,
                    house,
                    &setup.context.references,
                    p,
                    ProfileContext::Natal,
                )
                .unwrap()
        };
        let a = calculate(&narrow);
        let b = calculate(&wide);
        for x in a
            .positions
            .iter()
            .filter(|x| x.apparent_speed_deg_per_day.is_some())
        {
            let y = b
                .positions
                .iter()
                .find(|y| y.chart_object_id == x.chart_object_id)
                .unwrap();
            assert_eq!(x.longitude_deg, y.longitude_deg);
            assert_eq!(y.motion_state_id, Some(stationary));
        }
        let find = |chart: &astral_calculator::domain::CalculatedChartFacts| {
            chart
                .aspects
                .iter()
                .filter(|a| a.phase_state == "exact")
                .count()
        };
        assert!(
            find(&b) > find(&a),
            "phase threshold must change exact classifications"
        );
        assert!(b
            .aspects
            .iter()
            .filter(|a| a.phase_state == "exact")
            .all(|a| a.is_applying.is_none()));
    }
}
