use super::support::{matrix, Setup};
use astral_calculator::astrology::aspects::aspect_phase;
use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Cohort {
    aspects: Vec<Witness>,
}
#[derive(Deserialize)]
struct Witness {
    case: String,
    birth_utc: DateTime<Utc>,
    source: String,
    target: String,
    aspect: String,
    phase: String,
    orb_deg: f64,
}

fn angle(s: &str) -> f64 {
    match s {
        "conjunction" => 0.0,
        "sextile" => 60.0,
        "square" => 90.0,
        "trine" => 120.0,
        "opposition" => 180.0,
        _ => panic!("unknown aspect {s}"),
    }
}
fn distance(a: f64, b: f64, angle: f64) -> f64 {
    let separation = ((a - b + 180.0).rem_euclid(360.0) - 180.0).abs();
    (separation - angle).abs()
}

#[tokio::test]
async fn historical_phase_cohort_uses_recomputed_positions() {
    let setup = Setup::new().await;
    let cohort: Cohort = serde_json::from_str(include_str!(
        "fixtures/calculation/historical_aspect_cohort.json"
    ))
    .unwrap();
    let mut counts = BTreeMap::<String, usize>::new();
    let mut body_exact = 0;
    let mut angle_exact = 0;
    let mut max_angle_error: f64 = 0.0;
    for case in matrix() {
        let input = setup.input(&case).await;
        let chart = setup.chart(&input);
        assert_eq!(chart.positions.len(), 14, "{}", case.code);
        let bodies: Vec<i32> = setup
            .context
            .chart_objects
            .iter()
            .filter_map(|o| o.swe_id)
            .collect();
        let samples = |seconds| {
            setup
                .engine
                .geocentric_samples(case.instant() + Duration::seconds(seconds), &bodies)
                .unwrap()
        };
        let before = samples(-60);
        let after = samples(60);
        let longitude =
            |name: &str, samples: &astral_calculator::astrology::ephemeris::GeocentricSamples| {
                let id = setup
                    .context
                    .chart_objects
                    .iter()
                    .find(|o| o.code == name)
                    .unwrap()
                    .swe_id
                    .unwrap();
                samples
                    .positions
                    .iter()
                    .find(|p| p.body == id)
                    .unwrap()
                    .longitude
            };
        for w in cohort.aspects.iter().filter(|w| w.case == case.code) {
            assert_eq!(w.birth_utc, case.instant());
            let get = |name: &str| {
                chart
                    .positions
                    .iter()
                    .find(|p| p.object_code == name)
                    .unwrap()
            };
            let a = get(&w.source);
            let b = get(&w.target);
            let alpha = angle(&w.aspect);
            let m = aspect_phase(
                a.longitude_deg,
                a.apparent_speed_deg_per_day,
                b.longitude_deg,
                b.apparent_speed_deg_per_day,
                alpha,
                setup.profiles[0].profile.phase_exact_deg,
            );
            assert_eq!(
                m.phase.code(),
                w.phase,
                "{} {} {} {}",
                case.code,
                w.source,
                w.target,
                w.aspect
            );
            if a.apparent_speed_deg_per_day.is_some() && b.apparent_speed_deg_per_day.is_some() {
                assert!(
                    (m.orb_deg - w.orb_deg).abs() < 0.0002,
                    "{} {} {}: {} vs {}",
                    case.code,
                    w.source,
                    w.target,
                    m.orb_deg,
                    w.orb_deg
                );
            }
            if a.apparent_speed_deg_per_day.is_none() || b.apparent_speed_deg_per_day.is_none() {
                max_angle_error = max_angle_error.max((m.orb_deg - w.orb_deg).abs());
            }
            *counts.entry(w.phase.clone()).or_default() += 1;
            if a.apparent_speed_deg_per_day.is_none() || b.apparent_speed_deg_per_day.is_none() {
                if w.phase == "exact" {
                    angle_exact += 1;
                }
                assert!(matches!(w.phase.as_str(), "exact" | "indeterminate"));
                continue;
            }
            if w.phase == "exact" {
                body_exact += 1;
                continue;
            }
            let minus = distance(
                longitude(&w.source, &before),
                longitude(&w.target, &before),
                alpha,
            );
            let plus = distance(
                longitude(&w.source, &after),
                longitude(&w.target, &after),
                alpha,
            );
            let observed = if (plus - minus).abs() > 1e-10 {
                if plus < minus {
                    "applying"
                } else {
                    "separating"
                }
            } else {
                let left = samples(-1);
                let right = samples(1);
                let l = distance(
                    longitude(&w.source, &left),
                    longitude(&w.target, &left),
                    alpha,
                );
                let r = distance(
                    longitude(&w.source, &right),
                    longitude(&w.target, &right),
                    alpha,
                );
                if r < l {
                    "applying"
                } else {
                    "separating"
                }
            };
            assert_eq!(
                observed, w.phase,
                "independent ±60s {} {} {}",
                case.code, w.source, w.target
            );
        }
    }
    assert_eq!(cohort.aspects.len(), 213);
    assert_eq!(
        counts.get("applying").copied().unwrap_or_default()
            + counts.get("separating").copied().unwrap_or_default(),
        93
    );
    assert_eq!(counts.get("indeterminate"), Some(&114));
    assert_eq!(body_exact, 4);
    assert_eq!(angle_exact, 2);
    eprintln!("Historical angle orb maximum deviation: {max_angle_error:.9} degrees");
}

#[test]
fn phase_boundaries_and_relative_motion() {
    let cases = [
        (359.0, Some(1.0), 0.0, Some(0.0), 0.0, "applying"),
        (1.0, Some(1.0), 0.0, Some(0.0), 0.0, "separating"),
        (179.0, Some(-1.0), 0.0, Some(0.0), 180.0, "separating"),
        (181.0, Some(-1.0), 0.0, Some(0.0), 180.0, "applying"),
        (89.0, Some(-0.2), 0.0, Some(-1.0), 90.0, "applying"),
        (89.0, Some(1.0), 0.0, Some(1.0), 90.0, "indeterminate"),
        (89.0, Some(1.00000001), 0.0, Some(1.0), 90.0, "applying"),
        (89.0, Some(-1.00000001), 0.0, Some(-1.0), 90.0, "separating"),
        (0.0, Some(1.0), 0.0, Some(0.0), 90.0, "indeterminate"),
        (89.0, Some(1.0), 0.0, None, 90.0, "indeterminate"),
        (90.05, None, 0.0, None, 90.0, "exact"),
    ];
    for (a, va, b, vb, alpha, expected) in cases {
        let m = aspect_phase(a, va, b, vb, alpha, 0.1);
        assert_eq!(m.phase.code(), expected, "{a} {b} {alpha}");
        assert_eq!(
            m.is_applying(),
            match expected {
                "applying" => Some(true),
                "separating" => Some(false),
                _ => None,
            }
        );
    }
}

#[derive(Deserialize)]
struct Horizons {
    cases: Vec<Reference>,
}
#[derive(Deserialize)]
struct Reference {
    #[serde(rename = "case")]
    case: String,
    source: i32,
    target: i32,
    angle: f64,
    source_lon: [f64; 2],
    target_lon: [f64; 2],
    phase: String,
}

#[tokio::test]
async fn phases_agree_with_independent_horizons_witnesses() {
    let setup = Setup::new().await;
    let refs: Horizons =
        serde_json::from_str(include_str!("fixtures/calculation/geometry_horizons.json")).unwrap();
    for r in refs.cases {
        let case = matrix().into_iter().find(|c| c.code == r.case).unwrap();
        // Map JPL identifiers to the Swiss body identifiers published in the chart catalogue.
        let swiss = |jpl| match jpl {
            10 => 0,
            301 => 1,
            299 => 3,
            799 => 7,
            999 => 9,
            _ => panic!("unknown JPL id"),
        };
        let ids = [swiss(r.source), swiss(r.target)];
        let at = setup
            .engine
            .geocentric_samples(case.instant(), &ids)
            .unwrap();
        let later = setup
            .engine
            .geocentric_samples(case.instant() + Duration::seconds(60), &ids)
            .unwrap();
        for (index, sample) in [&at, &later].iter().enumerate() {
            for (p, reference) in sample
                .positions
                .iter()
                .zip([r.source_lon[index], r.target_lon[index]])
            {
                let error = ((p.longitude - reference + 180.0).rem_euclid(360.0) - 180.0).abs();
                assert!(
                    error <= 1.0 / 3600.0,
                    "{} body {} error {error}",
                    r.case,
                    p.body
                );
            }
        }
        let source = &at.positions[0];
        let target = &at.positions[1];
        let m = aspect_phase(
            source.longitude,
            Some(source.longitude_speed),
            target.longitude,
            Some(target.longitude_speed),
            r.angle,
            setup.profiles[0].profile.phase_exact_deg,
        );
        assert_eq!(m.phase.code(), r.phase, "{}", r.case);
        let orb = |i| {
            let a = r.source_lon[i];
            let b = r.target_lon[i];
            ((((a - b + 180.0) as f64).rem_euclid(360.0) - 180.0).abs() - r.angle).abs()
        };
        assert!(orb(1) < orb(0), "JPL {}", r.case);
    }
}
