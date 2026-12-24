use astral_calculator::application::chart_context::resolve_candidate_birth;
use astral_calculator::domain::CandidateBirth;
use chrono::NaiveDate;
use serde_json::{json, Value};

fn birth(date: &str, precision: Value) -> CandidateBirth {
    serde_json::from_value(json!({
        "date": date, "precision": precision,
        "location": {"latitude_deg": 48.8566, "longitude_deg": 2.3522},
        "systems": {"zodiacal_reference_system": "tropical",
            "coordinate_reference_system": "geocentric", "house_system": "placidus"}
    }))
    .unwrap()
}

#[test]
fn rejects_unsupported_systems_and_invalid_coordinates_for_all_precisions() {
    for precision in [
        json!({"precision":"exact", "time":"12:00:00", "timezone":"UTC"}),
        json!({"precision":"approximate", "time":"12:00:00", "timezone":"UTC"}),
        json!({"precision":"unknown", "timezone":"UTC"}),
    ] {
        let original = birth("2000-01-01", precision);
        for zodiac in ["sidereal", "draconic", "unknown"] {
            let mut input = original.clone();
            input.systems.zodiacal_reference_system = zodiac.into();
            input.location = None;
            assert!(resolve_candidate_birth(&input, 180000).is_err(), "{zodiac}");
        }
        let mut input = original.clone();
        input.systems.coordinate_reference_system = "heliocentric".into();
        assert!(resolve_candidate_birth(&input, 180000).is_err());
        let mut input = original.clone();
        input.systems.house_system = "invalid".into();
        assert!(resolve_candidate_birth(&input, 180000).is_err());
        for (lat, lon) in [(91.0, 0.0), (0.0, 362.3522), (f64::NAN, 0.0)] {
            let mut input = original.clone();
            let location = input.location.as_mut().unwrap();
            location.latitude_deg = lat;
            location.longitude_deg = lon;
            assert!(resolve_candidate_birth(&input, 180000).is_err());
        }
        for (lat, lon) in [(-90.0, -180.0), (90.0, 180.0)] {
            let mut input = original.clone();
            let location = input.location.as_mut().unwrap();
            location.latitude_deg = lat;
            location.longitude_deg = lon;
            assert!(resolve_candidate_birth(&input, 180000).is_ok());
        }
    }
}

#[test]
fn rejects_nonexistent_days_and_resolves_dst_offsets() {
    for precision in [
        json!({"precision":"exact","time":"02:30:00","timezone":"Europe/Paris"}),
        json!({"precision":"approximate","time":"02:30:00","timezone":"Europe/Paris"}),
    ] {
        assert!(resolve_candidate_birth(&birth("2024-03-31", precision.clone()), 180000).is_err());
        assert!(resolve_candidate_birth(&birth("2024-10-27", precision), 180000).is_err());
    }
    for (offset, expected) in [
        (7200, "2024-10-27T00:30:00+00:00"),
        (3600, "2024-10-27T01:30:00+00:00"),
    ] {
        let input = birth(
            "2024-10-27",
            json!({"precision":"exact","time":"02:30:00",
            "timezone":"Europe/Paris","utc_offset_seconds":offset}),
        );
        assert_eq!(
            resolve_candidate_birth(&input, 180000)
                .unwrap()
                .exact_utc
                .unwrap()
                .to_rfc3339(),
            expected
        );
    }
    let skipped = birth(
        "2011-12-30",
        json!({"precision":"unknown","timezone":"Pacific/Apia"}),
    );
    assert!(resolve_candidate_birth(&skipped, 180000).is_err());
}

#[test]
fn kathmandu_matches_utc_without_location() {
    let mut input = birth(
        "2000-01-01",
        json!({"precision":"exact","time":"17:45:00","timezone":"Asia/Kathmandu"}),
    );
    input.location = None;
    assert_eq!(input.date, NaiveDate::from_ymd_opt(2000, 1, 1).unwrap());
    assert_eq!(
        resolve_candidate_birth(&input, 180000)
            .unwrap()
            .exact_utc
            .unwrap()
            .to_rfc3339(),
        "2000-01-01T12:00:00+00:00"
    );
}

#[test]
fn civil_day_windows_follow_local_boundaries() {
    for (date, hours) in [("2024-03-31", 23), ("2024-10-27", 25), ("2024-02-01", 24)] {
        for precision in [
            json!({"precision":"unknown","timezone":"Europe/Paris"}),
            json!({"precision":"approximate","time":"12:00:00","timezone":"Europe/Paris"}),
        ] {
            let resolved = resolve_candidate_birth(&birth(date, precision), 180000).unwrap();
            let (start, end) = resolved.utc_window.unwrap();
            assert_eq!((end - start).num_hours(), hours);
        }
    }
    let preceding = birth(
        "2011-12-29",
        json!({"precision":"unknown","timezone":"Pacific/Apia"}),
    );
    let (start, end) = resolve_candidate_birth(&preceding, 180000)
        .unwrap()
        .utc_window
        .unwrap();
    assert_eq!((end - start).num_hours(), 24);
}

#[test]
fn explicit_window_rejects_nonexistent_local_boundary() {
    let input = birth(
        "2024-03-31",
        json!({"precision":"approximate","time":"12:00:00",
        "timezone":"Europe/Paris","interval":{"start":"2024-03-31T02:30:00","end":"2024-04-01T00:00:00"}}),
    );
    assert!(resolve_candidate_birth(&input, 180000).is_err());
}

use astral_calculator::application::chart_context::{CandidateChartReader, LinkedChartIdentity};
use astral_calculator::domain::{AstrologyProfile, CandidateRequest};
use astral_calculator::engine::AstroEngineRequest;
use astral_calculator::features::horoscope::HoroscopeCalculationRequest;
use astral_calculator::features::simplified::AstroSimplifiedNatalRequest;
use astral_calculator::infra::db::reference_repository::ReferenceRepository;
use astral_calculator::runtime::RuntimeError;
use async_trait::async_trait;
use sqlx::postgres::PgPoolOptions;

struct Linked(LinkedChartIdentity);

#[async_trait]
impl CandidateChartReader for Linked {
    async fn linked_chart_identity(&self, id: i32) -> Result<LinkedChartIdentity, RuntimeError> {
        assert_eq!(id, self.0.chart_calculation_id);
        Ok(self.0.clone())
    }
}

#[tokio::test]
async fn candidate_paths_share_system_and_civil_validation() {
    let url = std::env::var("DATABASE_URL").expect("isolated recipe database required");
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .unwrap();
    let version: i32 = sqlx::query_scalar(
        "SELECT id FROM astral_reference_versions WHERE version = 'calculation_2026_v1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let repo = ReferenceRepository::new(pool);
    for school in [AstrologyProfile::Traditional, AstrologyProfile::Modern] {
        let linked = Linked(LinkedChartIdentity {
            chart_calculation_id: 42,
            astrology_profile: school,
            reference_version_id: version,
        });
        let selection = json!({"astrology_profile": school.code(), "reference_version_id":version,
            "interpretation_profile_code":"natal_basic","predictive_profile_code":"daily"});
        for precision in [
            json!({"precision":"exact","time":"17:45:00","timezone":"Asia/Kathmandu"}),
            json!({"precision":"approximate","time":"17:45:00","timezone":"Asia/Kathmandu"}),
            json!({"precision":"unknown","timezone":"Asia/Kathmandu"}),
        ] {
            let input: CandidateRequest<CandidateBirth> = serde_json::from_value(json!({
                "subject_label":"B", "selection":selection, "input":birth("2000-01-01", precision)
            }))
            .unwrap();
            let full = AstroEngineRequest::prepare_candidate(&repo, &input)
                .await
                .unwrap();
            let simple = AstroSimplifiedNatalRequest::prepare_candidate(&repo, &input)
                .await
                .unwrap();
            assert_eq!(full.precision.exact_utc, simple.precision.exact_utc);
            assert_eq!(full.precision.utc_window, simple.precision.utc_window);
            let mut absent = input.clone();
            absent.input.location = None;
            assert!(AstroEngineRequest::prepare_candidate(&repo, &absent)
                .await
                .is_err());
            assert!(
                AstroSimplifiedNatalRequest::prepare_candidate(&repo, &absent)
                    .await
                    .is_ok()
            );
            for zodiac in ["sidereal", "draconic"] {
                let mut unsupported = absent.clone();
                unsupported.input.systems.zodiacal_reference_system = zodiac.into();
                assert!(AstroEngineRequest::prepare_candidate(&repo, &unsupported)
                    .await
                    .is_err());
                assert!(
                    AstroSimplifiedNatalRequest::prepare_candidate(&repo, &unsupported)
                        .await
                        .is_err()
                );
            }
        }
        let mut horoscope: CandidateRequest<HoroscopeCalculationRequest> = serde_json::from_value(json!({
            "selection":selection, "input":{"contract_version":"candidate","service_code":"daily",
                "chart_calculation_id":"42", "period":{"date":"2000-01-01","timezone":"Asia/Kathmandu"},
                "house_system_code":"placidus", "slots":[{"slot_code":"a","start_local_time":"16:00",
                "end_local_time":"18:00","reference_local_time":"17:45"}]}
        })).unwrap();
        assert!(
            HoroscopeCalculationRequest::prepare_candidate(&repo, &linked, &horoscope)
                .await
                .is_ok()
        );
        horoscope.input.house_system_code = Some("invalid".into());
        assert!(
            HoroscopeCalculationRequest::prepare_candidate(&repo, &linked, &horoscope)
                .await
                .is_err()
        );
        horoscope.input.house_system_code = None;
        horoscope.input.period.date = "2011-12-30".into();
        horoscope.input.period.timezone = "Pacific/Apia".into();
        horoscope.input.slots.clear();
        assert!(
            HoroscopeCalculationRequest::prepare_candidate(&repo, &linked, &horoscope)
                .await
                .is_err()
        );
        horoscope.input.period.date = "2024-03-31".into();
        horoscope.input.period.timezone = "Europe/Paris".into();
        horoscope.input.slots.push(
            serde_json::from_value(json!({"slot_code":"a",
            "start_local_time":"01:00","end_local_time":"04:00","reference_local_time":"02:30"}))
            .unwrap(),
        );
        assert!(
            HoroscopeCalculationRequest::prepare_candidate(&repo, &linked, &horoscope)
                .await
                .is_err()
        );
    }
}

#[test]
fn rejects_leap_seconds_and_fractional_civil_instants() {
    for time in ["12:00:00.5", "23:59:60"] {
        let input = birth(
            "2000-01-01",
            json!({"precision":"exact","time":time,"timezone":"UTC"}),
        );
        assert!(resolve_candidate_birth(&input, 180000).is_err());
        assert!(astral_calculator::engine::local_birth_to_utc("2000-01-01", time, "UTC").is_err());
    }
}

#[test]
fn reports_embedded_timezone_database_version() {
    assert_eq!(chrono_tz::IANA_TZDB_VERSION, "2025b");
}

#[cfg(all(feature = "swisseph-engine", feature = "test-utils"))]
mod calculation_ephemeris_native_sources;

#[cfg(all(feature = "swisseph-engine", feature = "test-utils"))]
mod calculation_ephemeris_positions;
