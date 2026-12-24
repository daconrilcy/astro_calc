use std::collections::{BTreeMap, BTreeSet};

use astral_calculator::application::calculation_references::load_calculation_profile;
use astral_calculator::application::chart_context::load_chart_context;
use astral_calculator::astrology::ephemeris::{EphemerisEngine, SwissEphemerisEngine};
use astral_calculator::astrology::profile::ProfileContext;
use astral_calculator::astrology::transits::{calculate_instant_facts, InstantTransitFacts};
use astral_calculator::domain::{
    CalculationProfileSnapshot, NatalChartInput, ObjectPositionFact, ProfileBodyClass,
    ProfileEndpoint,
};
use astral_calculator::infra::db::{
    horoscope_repository::HoroscopeRepository, reference_repository::ReferenceRepository,
};
use chrono::{DateTime, Utc};

struct Fixture {
    engine: SwissEphemerisEngine,
    input: NatalChartInput,
    context: astral_calculator::application::chart_context::ChartContextData,
    profile: CalculationProfileSnapshot,
    objects: Vec<astral_calculator::domain::ChartObject>,
    natal: astral_calculator::domain::CalculatedChartFacts,
}

fn instant(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

impl Fixture {
    async fn new(school: &str) -> Self {
        let expected = std::env::var("ASTRAL_CALCULATION_TEST_DATABASE").unwrap();
        assert!(expected.starts_with('p') && expected.contains('_'));
        let pool = sqlx::PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
            .await
            .unwrap();
        let identity: (String, String) =
            sqlx::query_as("SELECT current_database(), current_schema()")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(identity, (expected, "public".into()));
        let version: i32 = sqlx::query_scalar(
            "SELECT id FROM astral_reference_versions WHERE version = 'calculation_2026_v1'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let repository = ReferenceRepository::new(pool.clone());
        let house = repository
            .house_system_id_by_code("placidus")
            .await
            .unwrap();
        let context = load_chart_context(&repository, version, house)
            .await
            .unwrap();
        let profile = load_calculation_profile(&repository, version, school)
            .await
            .unwrap();
        let supported = HoroscopeRepository::new(pool)
            .horoscope_supported_objects()
            .await
            .unwrap();
        let codes: BTreeSet<_> = supported.iter().map(|o| o.object_code.as_str()).collect();
        let objects: Vec<_> = context
            .chart_objects
            .iter()
            .filter(|o| codes.contains(o.code.as_str()))
            .cloned()
            .collect();
        assert_eq!(
            objects.iter().map(|o| o.code.as_str()).collect::<Vec<_>>(),
            ["moon", "venus", "mars"]
        );
        let input = NatalChartInput {
            subject_label: None,
            birth_datetime_utc: instant("2000-01-01T12:00:00Z"),
            latitude_deg: 48.8566,
            longitude_deg: 2.3522,
            altitude_m: None,
            reference_version_id: version,
            calculation_profile_id: Some(profile.profile.id),
            zodiacal_reference_system_id: context.references.tropical_zodiacal_reference_system_id,
            coordinate_reference_system_id: context
                .references
                .geocentric_coordinate_reference_system_id,
            house_system_id: house,
            product_code: None,
            language_code: None,
            client_idempotency_key: None,
        };
        let engine = SwissEphemerisEngine::new(std::env::var_os("ASTRAL_EPHEMERIS_PATH").unwrap());
        let natal = engine
            .calculate_profile_chart(
                &input,
                &context.chart_objects,
                &context.aspect_definitions,
                Some(&context.house_system),
                &context.references,
                &profile,
                ProfileContext::Natal,
            )
            .unwrap();
        Self {
            engine,
            input,
            context,
            profile,
            objects,
            natal,
        }
    }

    fn sky(&self, time: DateTime<Utc>) -> Vec<ObjectPositionFact> {
        let mut input = self.input.clone();
        input.birth_datetime_utc = time;
        self.engine
            .calculate_profile_chart(
                &input,
                &self.objects,
                &self.context.aspect_definitions,
                None,
                &self.context.references,
                &self.profile,
                ProfileContext::SkyToSky,
            )
            .unwrap()
            .positions
    }

    fn facts(
        &self,
        time: DateTime<Utc>,
        sky: &[ObjectPositionFact],
        natal: &[ObjectPositionFact],
    ) -> Result<InstantTransitFacts, astral_calculator::shared::error::RuntimeError> {
        calculate_instant_facts(
            time,
            &self.objects,
            sky,
            natal,
            &self.natal.house_cusps,
            &self.profile,
        )
    }
}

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

pub(super) fn oracle_rule(
    profile: &CalculationProfileSnapshot,
    context: ProfileContext,
    aspect: i32,
    source: i32,
    target: i32,
) -> (i32, f64) {
    let mut candidates = Vec::new();
    for rule in &profile.rules {
        if rule.aspect_id != aspect
            || (rule.calculation_context != context.code() && rule.calculation_context != "any")
        {
            continue;
        }
        let direct = endpoint_matches(profile, &rule.source, source)
            && endpoint_matches(profile, &rule.target, target);
        let reverse = context == ProfileContext::SkyToSky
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
    let (_, id, limit) = candidates.first().expect("required rule");
    (*id, *limit)
}

// Independently enumerate endpoints, ranked rules and angular membership.
fn oracle(
    left: &[ObjectPositionFact],
    right: &[ObjectPositionFact],
    profile: &CalculationProfileSnapshot,
    context: ProfileContext,
) -> BTreeMap<(i32, i32, i32), f64> {
    let mut result = BTreeMap::new();
    for source in left {
        for target in right {
            if context == ProfileContext::SkyToSky
                && source.chart_object_id >= target.chart_object_id
            {
                continue;
            }
            let raw = (source.longitude_deg - target.longitude_deg).abs();
            let separation = raw.min(360.0 - raw);
            for aspect in &profile.aspects {
                let (_, limit) = oracle_rule(
                    profile,
                    context,
                    aspect.aspect_id,
                    source.chart_object_id,
                    target.chart_object_id,
                );
                let distance = (separation - aspect.angle).abs();
                if distance <= limit {
                    result.insert(
                        (
                            source.chart_object_id,
                            target.chart_object_id,
                            aspect.aspect_id,
                        ),
                        distance,
                    );
                }
            }
        }
    }
    result
}

fn assert_oracle(fixture: &Fixture, sky: &[ObjectPositionFact], facts: &InstantTransitFacts) {
    let expected_sky = oracle(sky, sky, &fixture.profile, ProfileContext::SkyToSky);
    let expected_natal = oracle(
        sky,
        &fixture.natal.positions,
        &fixture.profile,
        ProfileContext::TransitToNatal,
    );
    for (actual, expected) in [
        (&facts.sky_aspects, expected_sky),
        (&facts.natal_transits, expected_natal),
    ] {
        assert_eq!(actual.len(), expected.len());
        for matched in actual {
            let distance = expected
                .get(&(matched.source_id, matched.target_id, matched.aspect_id))
                .unwrap();
            assert!((matched.measurement.orb_deg - distance).abs() < 1e-10);
            assert!(matched.measurement.orb_deg <= matched.orb.limit_deg);
        }
    }
}

#[tokio::test]
async fn weekly_instants_match_independent_pairs_in_both_schools() {
    for school in ["traditional", "modern"] {
        let fixture = Fixture::new(school).await;
        let mut counts = Vec::new();
        for day in 7..=13 {
            let time = instant(&format!("2026-06-{day:02}T10:00:00Z"));
            let sky = fixture.sky(time);
            let facts = fixture.facts(time, &sky, &fixture.natal.positions).unwrap();
            assert_eq!(facts.positions.len(), 3);
            assert_eq!(facts.natal_targets.len(), 14);
            assert_eq!(facts.sky_aspects.len(), usize::from(day == 11));
            if day == 11 {
                let pair = &facts.sky_aspects[0];
                let codes: BTreeSet<_> = facts
                    .positions
                    .iter()
                    .filter(|p| {
                        [pair.source_id, pair.target_id].contains(&p.position.chart_object_id)
                    })
                    .map(|p| p.position.object_code.as_str())
                    .collect();
                assert_eq!(codes, BTreeSet::from(["moon", "venus"]));
                assert!((pair.measurement.orb_deg - 0.8931372).abs() < 0.00001);
                assert_eq!(
                    fixture
                        .profile
                        .aspects
                        .iter()
                        .find(|a| a.aspect_id == pair.aspect_id)
                        .unwrap()
                        .angle,
                    90.0
                );
            }
            counts.push(facts.natal_transits.len());
            assert_oracle(&fixture, &sky, &facts);
            let mut reversed_sky = sky.clone();
            let mut reversed_natal = fixture.natal.positions.clone();
            reversed_sky.reverse();
            reversed_natal.reverse();
            assert_eq!(
                facts,
                fixture.facts(time, &reversed_sky, &reversed_natal).unwrap()
            );
            if day == 7 {
                let mars = facts
                    .positions
                    .iter()
                    .find(|p| p.position.object_code == "mars")
                    .unwrap();
                let uranus = facts
                    .natal_targets
                    .iter()
                    .find(|p| p.position.object_code == "uranus")
                    .unwrap();
                assert_eq!(
                    (mars.natal_house_number, uranus.natal_house_number),
                    (1, 11)
                );
                let square = facts
                    .natal_transits
                    .iter()
                    .find(|m| {
                        m.source_id == mars.position.chart_object_id
                            && m.target_id == uranus.position.chart_object_id
                    })
                    .unwrap();
                assert!((square.measurement.orb_deg - 0.3125123).abs() < 0.00001);
            }
            if day == 12 {
                let moon = facts
                    .positions
                    .iter()
                    .find(|p| p.position.object_code == "moon")
                    .unwrap();
                let same = facts
                    .natal_transits
                    .iter()
                    .find(|m| {
                        m.source_id == moon.position.chart_object_id
                            && m.target_id == moon.position.chart_object_id
                    })
                    .unwrap();
                assert!((same.measurement.orb_deg - 0.2369091).abs() < 0.00001);
                assert_eq!(
                    fixture
                        .profile
                        .aspects
                        .iter()
                        .find(|a| a.aspect_id == same.aspect_id)
                        .unwrap()
                        .angle,
                    180.0
                );
            }
        }
        assert_eq!(counts, [2, 3, 7, 4, 5, 3, 1]);
    }
}

#[tokio::test]
async fn rejects_incomplete_duplicate_nonfinite_and_unbound_facts() {
    let fixture = Fixture::new("traditional").await;
    let time = instant("2026-06-07T10:00:00Z");
    let sky = fixture.sky(time);
    let natal = &fixture.natal.positions;
    assert!(fixture.facts(time, &sky[1..], natal).is_err());
    let mut bad = sky.clone();
    bad[1] = bad[0].clone();
    assert!(fixture.facts(time, &bad, natal).is_err());
    let mut bad = sky.clone();
    bad[0].longitude_deg = f64::NAN;
    assert!(fixture.facts(time, &bad, natal).is_err());
    let mut bad = sky.clone();
    bad[0].facts_json = None;
    assert!(fixture.facts(time, &bad, natal).is_err());
    assert!(fixture.facts(time, &sky, &natal[1..]).is_err());
    let mut bad = natal.clone();
    bad[0].house_number = None;
    assert!(fixture.facts(time, &sky, &bad).is_err());
    let mut cusps = fixture.natal.house_cusps.clone();
    cusps[0].longitude_deg = f64::INFINITY;
    assert!(calculate_instant_facts(
        time,
        &fixture.objects,
        &sky,
        natal,
        &cusps,
        &fixture.profile
    )
    .is_err());
}

#[tokio::test]
async fn absence_of_aspects_stays_empty() {
    let fixture = Fixture::new("traditional").await;
    let time = instant("2026-06-07T10:00:00Z");
    let mut sky = fixture.sky(time);
    sky.truncate(1);
    let mut objects = fixture.objects.clone();
    objects.truncate(1);
    let natal = &fixture.natal.positions;
    let mut found = false;
    for longitude in 0..3600 {
        sky[0].longitude_deg = longitude as f64 / 10.0;
        let facts = calculate_instant_facts(
            time,
            &objects,
            &sky,
            natal,
            &fixture.natal.house_cusps,
            &fixture.profile,
        )
        .unwrap();
        if facts.natal_transits.is_empty() {
            assert!(facts.sky_aspects.is_empty());
            found = true;
            break;
        }
    }
    assert!(
        found,
        "fixture must contain a longitude outside all natal orbs"
    );
}

#[tokio::test]
async fn selected_school_rule_controls_membership_without_rounding() {
    let mut fixture = Fixture::new("modern").await;
    let time = instant("2026-06-07T10:00:00Z");
    let sky = fixture.sky(time);
    let original = fixture.facts(time, &sky, &fixture.natal.positions).unwrap();
    let mars = sky
        .iter()
        .find(|p| p.object_code == "mars")
        .unwrap()
        .chart_object_id;
    let uranus = fixture
        .natal
        .positions
        .iter()
        .find(|p| p.object_code == "uranus")
        .unwrap()
        .chart_object_id;
    let square = original
        .natal_transits
        .iter()
        .find(|m| m.source_id == mars && m.target_id == uranus)
        .unwrap();
    let rule_id = square.orb.selected_rule_id.unwrap();
    let rule = fixture
        .profile
        .rules
        .iter_mut()
        .find(|r| r.id == rule_id)
        .unwrap();
    rule.orb_deg = square.measurement.orb_deg - f64::EPSILON;
    let narrower = fixture.facts(time, &sky, &fixture.natal.positions).unwrap();
    assert!(!narrower
        .natal_transits
        .iter()
        .any(|m| m.source_id == mars && m.target_id == uranus && m.aspect_id == square.aspect_id));
    assert_oracle(&fixture, &sky, &narrower);
}
