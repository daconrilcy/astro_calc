use std::path::PathBuf;

use astral_calculator::application::chart_context::load_default_chart_context;
use astral_calculator::astrology::angles::normalize_degrees;
use astral_calculator::astrology::ephemeris::{EphemerisEngine, SwissEphemerisEngine};
use astral_calculator::astrology::house_geometry::house_number_from_cusps;
use astral_calculator::astrology::motion::motion_state_for_speed;
use astral_calculator::astrology::zodiac::zodiac_slot_for_longitude;
use astral_calculator::domain::NatalChartInput;
use astral_calculator::features::simplified::{
    calculate_simplified_natal, AstroSimplifiedNatalRequest,
};
use astral_calculator::infra::db::reference_repository::ReferenceRepository;
use astral_calculator::infra::db::simplified_catalog_repository::SimplifiedCatalogRepository;
use chrono::{DateTime, TimeZone, Utc};
use sqlx::postgres::PgPoolOptions;

fn path() -> PathBuf {
    std::env::var_os("ASTRAL_EPHEMERIS_PATH")
        .expect("isolated ephemeris required")
        .into()
}

fn utc(y: i32, m: u32, d: u32, h: u32, min: u32, s: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(y, m, d, h, min, s).unwrap()
}

#[tokio::test]
async fn shared_positions_preserve_boundaries_and_local_geometry() {
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&std::env::var("DATABASE_URL").expect("isolated database required"))
        .await
        .unwrap();
    let repo = ReferenceRepository::new(pool.clone());
    let catalog = SimplifiedCatalogRepository::new(pool);
    let version = repo.default_reference_version_id().await.unwrap();
    let house = repo.house_system_id_by_code("placidus").await.unwrap();
    let zodiac = repo
        .zodiacal_reference_system_id_by_key("tropical")
        .await
        .unwrap();
    let context = load_default_chart_context(&repo, house).await.unwrap();
    let engine = SwissEphemerisEngine::new(path());
    for (second, longitude, sign) in [
        (23, 359.99998692575883, "pisces"),
        (24, 359.99999842439934, "pisces"),
        (25, 0.000009923039664, "aries"),
    ] {
        let instant = utc(2024, 3, 20, 3, 6, second);
        let sample = engine
            .geocentric_samples(instant, &[0])
            .unwrap()
            .positions
            .remove(0);
        assert!(
            (sample.longitude - longitude).abs() < 1e-8,
            "{second}: {}",
            sample.longitude
        );
        let input = NatalChartInput {
            subject_label: None,
            birth_datetime_utc: instant,
            latitude_deg: 48.8566,
            longitude_deg: 2.3522,
            altitude_m: None,
            reference_version_id: version,
            calculation_profile_id: None,
            zodiacal_reference_system_id: zodiac,
            coordinate_reference_system_id: context
                .references
                .geocentric_coordinate_reference_system_id,
            house_system_id: house,
            product_code: None,
            language_code: None,
            client_idempotency_key: None,
        };
        let chart = engine
            .calculate_chart(
                &input,
                &context.chart_objects,
                &context.aspect_definitions,
                &context.house_system,
                &context.references,
            )
            .unwrap();
        let sun = chart
            .positions
            .iter()
            .find(|p| p.object_code == "sun")
            .unwrap();
        assert_eq!(sun.sign_code, sign);
        assert_eq!(sun.longitude_deg, sample.longitude);
        assert!((0.0..360.0).contains(&sun.longitude_deg));
        assert_eq!(
            sun.house_number,
            house_number_from_cusps(sun.longitude_deg, &chart.house_cusps)
        );
        let request: AstroSimplifiedNatalRequest = serde_json::from_value(serde_json::json!({
            "request_contract_version":"astro_simplified_natal_request_v1",
            "birth":{"date":"2024-03-20","time":format!("03:06:{second:02}"),"timezone":"UTC",
                "location":{"latitude":48.8566,"longitude":2.3522}}
        }))
        .unwrap();
        let mut planetary_request = request.clone();
        planetary_request.birth.location = None;
        let planetary =
            calculate_simplified_natal(&repo, &catalog, &engine, &path(), planetary_request)
                .await
                .unwrap();
        let planetary_sun = planetary
            .facts
            .iter()
            .find(|p| p.object_code == "sun")
            .unwrap();
        assert_eq!(planetary_sun.sign_code, sun.sign_code);
        assert_eq!(planetary_sun.longitude_deg, Some(sun.longitude_deg));
        let simple = calculate_simplified_natal(&repo, &catalog, &engine, &path(), request)
            .await
            .unwrap();
        let simple_sun = simple
            .facts
            .iter()
            .find(|p| p.object_code == "sun")
            .unwrap();
        assert_eq!(simple_sun.sign_code, sun.sign_code);
        assert_eq!(simple_sun.longitude_deg, Some(sun.longitude_deg));
    }

    let input = NatalChartInput {
        subject_label: None,
        birth_datetime_utc: utc(2000, 1, 1, 12, 0, 0),
        latitude_deg: 48.8566,
        longitude_deg: 2.3522,
        altitude_m: None,
        reference_version_id: version,
        calculation_profile_id: None,
        zodiacal_reference_system_id: zodiac,
        coordinate_reference_system_id: context
            .references
            .geocentric_coordinate_reference_system_id,
        house_system_id: house,
        product_code: None,
        language_code: None,
        client_idempotency_key: None,
    };
    let chart = engine
        .calculate_chart(
            &input,
            &context.chart_objects,
            &context.aspect_definitions,
            &context.house_system,
            &context.references,
        )
        .unwrap();
    for (code, expected) in [("ascendant", 26.77655749125933), ("mc", 281.78460581471296)] {
        let angle = chart
            .positions
            .iter()
            .find(|p| p.object_code == code)
            .unwrap();
        assert!(
            (angle.longitude_deg - expected).abs() < 1e-8,
            "{code}: {}",
            angle.longitude_deg
        );
    }
    let mut elsewhere = input.clone();
    elsewhere.latitude_deg = -33.8688;
    elsewhere.longitude_deg = 151.2093;
    let other = engine
        .calculate_chart(
            &elsewhere,
            &context.chart_objects,
            &context.aspect_definitions,
            &context.house_system,
            &context.references,
        )
        .unwrap();
    let sun = |positions: &[astral_calculator::domain::ObjectPositionFact]| {
        positions
            .iter()
            .find(|p| p.object_code == "sun")
            .unwrap()
            .longitude_deg
    };
    assert_eq!(sun(&chart.positions), sun(&other.positions));
    assert_ne!(
        chart
            .positions
            .iter()
            .find(|p| p.object_code == "sun")
            .unwrap()
            .altitude_deg,
        other
            .positions
            .iter()
            .find(|p| p.object_code == "sun")
            .unwrap()
            .altitude_deg
    );

    for (speed, expected) in [
        (f64::from_bits(0.0001_f64.to_bits() - 1), "stationary"),
        (0.0001, "stationary"),
        (f64::from_bits(0.0001_f64.to_bits() + 1), "direct"),
        (-f64::from_bits(0.0001_f64.to_bits() + 1), "retrograde"),
    ] {
        assert_eq!(
            motion_state_for_speed(Some(speed), &context.references.motion_states)
                .unwrap()
                .code,
            expected
        );
    }
    for (hour, expected) in [(21, "direct"), (22, "stationary"), (23, "retrograde")] {
        let position = engine
            .geocentric_samples(utc(2024, 4, 1, hour, 14, 30), &[2])
            .unwrap()
            .positions
            .remove(0);
        let state = motion_state_for_speed(
            Some(position.longitude_speed),
            &context.references.motion_states,
        )
        .unwrap();
        assert_eq!(state.code, expected, "speed {}", position.longitude_speed);
    }
}

#[test]
fn circle_boundaries_do_not_publish_360_or_negative_zero() {
    assert_eq!(normalize_degrees(-0.0).to_bits(), 0.0_f64.to_bits());
    let before = normalize_degrees(-f64::MIN_POSITIVE);
    assert_eq!(before, f64::from_bits(360.0_f64.to_bits() - 1));
    assert_eq!(zodiac_slot_for_longitude(before), 12);
    assert_eq!(zodiac_slot_for_longitude(0.0), 1);
    assert_eq!(zodiac_slot_for_longitude(360.0), 1);
    for boundary in (1..12).map(|n| n as f64 * 30.0) {
        let previous = f64::from_bits(boundary.to_bits() - 1);
        assert_eq!(
            zodiac_slot_for_longitude(previous) + 1,
            zodiac_slot_for_longitude(boundary)
        );
    }
}
