use super::support::{matrix, Setup};
use astral_calculator::application::chart_context::load_chart_context;
use astral_calculator::astrology::ephemeris::EphemerisEngine;
use astral_calculator::astrology::house_geometry::house_number_from_cusps;
use astral_calculator::astrology::profile::ProfileContext;
use astral_calculator::astrology::rulership::house_rulers;
use astral_calculator::domain::HouseCuspFact;
use astral_calculator::features::natal::payload::build::{
    build_basic_payload_with_geometry, BasicPayloadBuilderInput,
};
use astral_calculator::infra::db::catalog_repository::CatalogRepository;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

const SIGNS: [&str; 12] = [
    "aries",
    "taurus",
    "gemini",
    "cancer",
    "leo",
    "virgo",
    "libra",
    "scorpio",
    "sagittarius",
    "capricorn",
    "aquarius",
    "pisces",
];
const TRADITIONAL: [&str; 12] = [
    "mars", "venus", "mercury", "moon", "sun", "mercury", "venus", "mars", "jupiter", "saturn",
    "saturn", "jupiter",
];
const MODERN: [&str; 12] = [
    "mars", "venus", "mercury", "moon", "sun", "mercury", "venus", "pluto", "jupiter", "saturn",
    "uranus", "neptune",
];

#[derive(Deserialize)]
struct Cohort {
    houses: Vec<Witness>,
}
#[derive(Deserialize)]
struct Witness {
    case: String,
    house_system: String,
    house_number: i32,
    sign: String,
    traditional_ruler: String,
}

fn sign_index(longitude: f64) -> usize {
    (longitude.rem_euclid(360.0) / 30.0).floor() as usize
}

// Independently identify the preceding cusp by its backward angular distance.
fn preceding_house(longitude: f64, cusps: &[HouseCuspFact]) -> i32 {
    cusps
        .iter()
        .min_by(|a, b| {
            let da = (longitude - a.longitude_deg).rem_euclid(360.0);
            let db = (longitude - b.longitude_deg).rem_euclid(360.0);
            da.total_cmp(&db)
        })
        .unwrap()
        .house_number
}

#[tokio::test]
async fn house_matrix_checks_cusp_rulers_and_angle_sectors() {
    let setup = Setup::new().await;
    let cohort: Cohort = serde_json::from_str(include_str!(
        "fixtures/calculation/historical_house_cohort.json"
    ))
    .unwrap();
    let witnesses: BTreeMap<_, _> = cohort
        .houses
        .iter()
        .map(|w| {
            (
                (w.case.as_str(), w.house_system.as_str(), w.house_number),
                w,
            )
        })
        .collect();
    assert_eq!(witnesses.len(), 96);
    let mut checked = [0; 2];
    let mut witness_counts = [0; 2];
    let mut placements = 0;
    let mut empty_houses = 0;
    let mut intercepted_signs = 0;
    for system in ["placidus", "whole_sign", "equal", "porphyry"] {
        let house_id = setup.repo.house_system_id_by_code(system).await.unwrap();
        let context = load_chart_context(&setup.repo, setup.context.reference_version_id, house_id)
            .await
            .unwrap();
        for case in matrix() {
            let mut input = setup.input(&case).await;
            input.house_system_id = house_id;
            for (school, profile) in setup.profiles.iter().enumerate() {
                let chart = setup
                    .engine
                    .calculate_profile_chart(
                        &input,
                        &context.chart_objects,
                        &context.aspect_definitions,
                        Some(&context.house_system),
                        &context.references,
                        profile,
                        ProfileContext::Natal,
                    )
                    .unwrap();
                let rulers = house_rulers(&chart.house_cusps, profile).unwrap();
                assert_eq!(rulers.len(), 12);
                let mut cusp_signs = BTreeSet::new();
                for cusp in &chart.house_cusps {
                    let index = sign_index(cusp.longitude_deg);
                    cusp_signs.insert(index);
                    let ruler = rulers
                        .iter()
                        .find(|r| r.house_number == cusp.house_number)
                        .unwrap();
                    let sign = context
                        .references
                        .signs
                        .iter()
                        .find(|s| s.code == SIGNS[index])
                        .unwrap();
                    let code = if school == 0 {
                        TRADITIONAL[index]
                    } else {
                        MODERN[index]
                    };
                    let object = context
                        .chart_objects
                        .iter()
                        .find(|o| o.code == code)
                        .unwrap();
                    assert_eq!(cusp.sign_id, sign.id);
                    assert_eq!(ruler.sign_id, sign.id);
                    assert_eq!(
                        ruler.object_id, object.id,
                        "{} {system} {} school {school}",
                        case.code, cusp.house_number
                    );
                    let domicile = profile
                        .domiciles
                        .iter()
                        .find(|d| d.sign_id == sign.id)
                        .unwrap();
                    assert_eq!(ruler.weight, domicile.weight);
                    checked[school] += 1;
                    if let Some(w) = witnesses.get(&(case.code.as_str(), system, cusp.house_number))
                    {
                        assert_eq!(SIGNS[index], w.sign);
                        assert_eq!(TRADITIONAL[index], w.traditional_ruler);
                        witness_counts[school] += 1;
                    }
                    let occupied = chart.positions.iter().any(|p| {
                        p.apparent_speed_deg_per_day.is_some()
                            && preceding_house(p.longitude_deg, &chart.house_cusps)
                                == cusp.house_number
                    });
                    empty_houses += usize::from(!occupied);
                }
                intercepted_signs += 12 - cusp_signs.len();
                for angle in chart
                    .positions
                    .iter()
                    .filter(|p| p.apparent_speed_deg_per_day.is_none())
                {
                    let expected = preceding_house(angle.longitude_deg, &chart.house_cusps);
                    assert_eq!(
                        angle.house_number,
                        Some(expected),
                        "{} {system} {}",
                        case.code,
                        angle.object_code
                    );
                    if school == 0 && matches!(angle.object_code.as_str(), "mc" | "ic") {
                        placements += 1;
                    }
                }
                if case.code == "B" && system == "placidus" {
                    let ninth = rulers.iter().find(|r| r.house_number == 9).unwrap();
                    let jupiter = context
                        .chart_objects
                        .iter()
                        .find(|o| o.code == "jupiter")
                        .unwrap();
                    assert_eq!(ninth.object_id, jupiter.id);
                    assert_eq!(
                        ninth.sign_id,
                        context
                            .references
                            .signs
                            .iter()
                            .find(|s| s.code == "sagittarius")
                            .unwrap()
                            .id
                    );
                }
            }
        }
    }
    assert_eq!(checked, [384, 384]);
    assert_eq!(witness_counts, [96, 96]);
    assert_eq!(placements, 64);
    assert!(empty_houses > 0);
    assert!(intercepted_signs > 0);
}

#[test]
fn cusp_arcs_are_half_open_and_invalid_partitions_are_rejected() {
    let cusps: Vec<_> = (0..12)
        .map(|i| HouseCuspFact {
            house_id: i + 1,
            house_number: i + 1,
            sign_id: i + 1,
            longitude_deg: (350.0 + f64::from(i) * 30.0) % 360.0,
        })
        .collect();
    for cusp in &cusps {
        assert_eq!(
            house_number_from_cusps(cusp.longitude_deg, &cusps),
            Some(cusp.house_number)
        );
        let just_before = (cusp.longitude_deg - 0.000001).rem_euclid(360.0);
        assert_eq!(
            house_number_from_cusps(just_before, &cusps),
            Some(preceding_house(just_before, &cusps))
        );
    }
    assert_eq!(house_number_from_cusps(0.0, &cusps), Some(1));
    assert_eq!(house_number_from_cusps(360.0, &cusps), Some(1));
    let mut zero = cusps.clone();
    for (i, cusp) in zero.iter_mut().enumerate() {
        cusp.longitude_deg = i as f64 * 30.0;
    }
    assert_eq!(house_number_from_cusps(0.0, &zero), Some(1));
    assert_eq!(house_number_from_cusps(360.0, &zero), Some(1));
    assert_eq!(house_number_from_cusps(-0.000001, &zero), Some(12));
    assert_eq!(house_number_from_cusps(f64::NAN, &cusps), None);
    assert_eq!(house_number_from_cusps(0.0, &cusps[..11]), None);
    let mut duplicate = cusps.clone();
    duplicate[1].longitude_deg = duplicate[0].longitude_deg;
    assert_eq!(house_number_from_cusps(0.0, &duplicate), None);
    let mut unordered = cusps.clone();
    unordered.swap(3, 4);
    assert_eq!(house_number_from_cusps(0.0, &unordered), None);
    let mut invalid = cusps;
    invalid[3].longitude_deg = f64::INFINITY;
    assert_eq!(house_number_from_cusps(0.0, &invalid), None);
}

#[tokio::test]
async fn payload_uses_profile_cusps_and_preserves_symbolic_angle_association() {
    let setup = Setup::new().await;
    let case = matrix().into_iter().find(|c| c.code == "B").unwrap();
    let mut input = setup.input(&case).await;
    let version = setup.context.reference_version_id;
    let house_id = setup.repo.house_system_id_by_code("equal").await.unwrap();
    input.house_system_id = house_id;
    let context = load_chart_context(&setup.repo, version, house_id)
        .await
        .unwrap();
    let domiciles = setup.repo.domicile_ruler_references(version).await.unwrap();
    let catalogs = CatalogRepository::new(setup.repo.pool().clone());
    let catalog = catalogs
        .basic_payload_catalog("basic", "natal_structured_v14", version)
        .await
        .unwrap();
    for profile in &setup.profiles {
        let chart = setup
            .engine
            .calculate_profile_chart(
                &input,
                &context.chart_objects,
                &context.aspect_definitions,
                Some(&context.house_system),
                &context.references,
                profile,
                ProfileContext::Natal,
            )
            .unwrap();
        let builder = || BasicPayloadBuilderInput {
            chart_calculation_id: 1,
            input: &input,
            positions: &chart.positions,
            signals: &[],
            domicile_rulers: &domiciles,
            house_axes: &[],
            lunar_phases: &[],
            accidental_conditions: &[],
            sect_affinities: &[],
            catalog: &catalog,
            language_code: "fr",
        };
        let payload =
            build_basic_payload_with_geometry(builder(), &chart.house_cusps, profile).unwrap();
        let mut bad_cusps = chart.house_cusps.clone();
        bad_cusps[0].sign_id = -1;
        assert!(house_rulers(&bad_cusps, profile).is_err());
        let mut incomplete = profile.clone();
        incomplete.domiciles.pop();
        assert!(house_rulers(&chart.house_cusps, &incomplete).is_err());
        let mc = chart
            .positions
            .iter()
            .find(|p| p.object_code == "mc")
            .unwrap();
        assert_eq!(mc.house_number, Some(9));
        assert_eq!(
            mc.angle_context().unwrap().associated_house_number,
            Some(10)
        );
        let payload_mc = payload
            .angles
            .iter()
            .find(|a| a.angle_code == "mc")
            .unwrap();
        assert_eq!(payload_mc.house_number, 9);
        assert_eq!(
            payload
                .rulership_context
                .mc_ruler
                .as_ref()
                .unwrap()
                .sign_code,
            mc.sign_code
        );
        assert!(!payload.rulership_context.dominant_house_rulers.is_empty());
        for r in &payload.rulership_context.dominant_house_rulers {
            let house: i32 = r
                .source_code
                .strip_prefix("house_")
                .unwrap()
                .parse()
                .unwrap();
            let cusp = chart
                .house_cusps
                .iter()
                .find(|c| c.house_number == house)
                .unwrap();
            let index = sign_index(cusp.longitude_deg);
            let expected = if profile.profile.code == "traditional" {
                TRADITIONAL[index]
            } else {
                MODERN[index]
            };
            assert_eq!(r.sign_code, SIGNS[index]);
            assert_eq!(r.ruler_object_code, expected);
        }
        assert!(
            build_basic_payload_with_geometry(builder(), &chart.house_cusps[..11], profile)
                .is_err()
        );
    }
}
