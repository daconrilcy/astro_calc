use super::support::{matrix, Setup};
use astral_calculator::astrology::ephemeris::EphemerisEngine;
use astral_calculator::astrology::profile::ProfileContext;
use astral_calculator::features::natal::payload::build::{
    build_basic_payload_with_geometry, BasicPayloadBuilderInput,
};
use astral_calculator::infra::db::catalog_repository::CatalogRepository;

#[tokio::test]
async fn mercury_station_and_solar_horizon_match_independent_swiss_references() {
    let setup = Setup::new().await;
    let mut input = setup.input(&matrix()[1]).await;
    let version = setup.context.reference_version_id;
    let catalog = CatalogRepository::new(setup.repo.pool().clone())
        .basic_payload_catalog("basic", "natal_structured_v14", version)
        .await
        .unwrap();
    let domiciles = setup.repo.domicile_ruler_references(version).await.unwrap();
    let state = |code: &str| {
        setup
            .context
            .references
            .motion_states
            .iter()
            .find(|m| m.code == code)
            .unwrap()
            .id
    };
    // Independent Swiss Ephemeris UTC/UT calculation at Paris, sea level.
    for (time, speed, motion) in [
        ("2024-04-01T21:14:30Z", 0.00492779079215, "direct"),
        (
            "2024-04-01T22:14:30Z",
            -0.00000014769401317347883,
            "stationary",
        ),
        ("2024-04-01T23:14:30Z", -0.00492126245353, "retrograde"),
    ] {
        input.birth_datetime_utc = time.parse().unwrap();
        let chart = setup
            .engine
            .calculate_profile_chart(
                &input,
                &setup.context.chart_objects,
                &setup.context.aspect_definitions,
                Some(&setup.context.house_system),
                &setup.context.references,
                &setup.profiles[0],
                ProfileContext::Natal,
            )
            .unwrap();
        let mercury = chart
            .positions
            .iter()
            .find(|p| p.object_code == "mercury")
            .unwrap();
        assert!(
            (mercury.apparent_speed_deg_per_day.unwrap() - speed).abs() <= 1.0 / 3600.0,
            "{time}"
        );
        assert_eq!(mercury.motion_state_id, Some(state(motion)), "{time}");
    }
    for (time, altitude, sect) in [
        ("2000-01-01T07:50:21Z", -0.00161792707746, "night"),
        ("2000-01-01T07:50:22Z", 0.00058537783904, "day"),
        ("2000-01-01T15:57:32Z", 0.00096931136579, "day"),
        ("2000-01-01T15:57:33Z", -0.00123389847410, "night"),
    ] {
        input.birth_datetime_utc = time.parse().unwrap();
        for profile in &setup.profiles {
            let chart = setup
                .engine
                .calculate_profile_chart(
                    &input,
                    &setup.context.chart_objects,
                    &setup.context.aspect_definitions,
                    Some(&setup.context.house_system),
                    &setup.context.references,
                    profile,
                    ProfileContext::Natal,
                )
                .unwrap();
            let sun = chart
                .positions
                .iter()
                .find(|p| p.object_code == "sun")
                .unwrap();
            assert!(
                (sun.altitude_deg.unwrap() - altitude).abs() <= 1.0 / 3600.0,
                "{time}"
            );
            let payload = build_basic_payload_with_geometry(
                BasicPayloadBuilderInput {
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
                },
                &chart.house_cusps,
                profile,
            )
            .unwrap();
            assert_eq!(
                payload.chart_context.sect.chart_sect.as_deref(),
                Some(sect),
                "{time}"
            );
        }
    }
}
