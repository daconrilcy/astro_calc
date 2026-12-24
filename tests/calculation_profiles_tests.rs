use astral_calculator::application::calculation_references::load_calculation_profile;
use astral_calculator::application::chart_context::{CandidateChartReader, LinkedChartIdentity};
use astral_calculator::application::ports::CalculationProfileReader;
use astral_calculator::astrology::profile::{resolve_orb, validate_profile, ProfileContext};
use astral_calculator::domain::{AstrologyProfile, CandidateBirth, CandidateRequest};
use astral_calculator::domain::{CalculationProfileSnapshot, ProfileBodyClass};
use astral_calculator::engine::AstroEngineRequest;
use astral_calculator::features::horoscope::HoroscopeCalculationRequest;
use astral_calculator::features::simplified::AstroSimplifiedNatalRequest;
use astral_calculator::infra::db::reference_repository::ReferenceRepository;
use astral_calculator::runtime::RuntimeError;
use async_trait::async_trait;
use sqlx::postgres::PgPoolOptions;
use std::sync::atomic::{AtomicUsize, Ordering};

async fn repository() -> ReferenceRepository {
    let url = std::env::var("DATABASE_URL").expect("set DATABASE_URL to isolated V05 database");
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .unwrap();
    ReferenceRepository::new(pool)
}

async fn snapshot(repo: &ReferenceRepository, code: &str) -> CalculationProfileSnapshot {
    let version: i32 = sqlx::query_scalar(
        "SELECT id FROM astral_reference_versions WHERE version = 'calculation_2026_v1'",
    )
    .fetch_one(repo.pool())
    .await
    .unwrap();
    load_calculation_profile(repo, version, code).await.unwrap()
}

fn aspect(snapshot: &CalculationProfileSnapshot, code: &str) -> i32 {
    snapshot
        .aspects
        .iter()
        .find(|a| a.code == code)
        .unwrap()
        .aspect_id
}

#[tokio::test]
async fn published_profiles_are_distinct_complete_and_order_independent() {
    let repo = repository().await;
    for code in ["traditional", "modern"] {
        let mut profile = snapshot(&repo, code).await;
        assert_eq!(profile.domiciles.len(), 12);
        assert_eq!(profile.aspects.len(), 5);
        let conjunction = aspect(&profile, "conjunction");
        let source = 1;
        let target = 3;
        let expected =
            resolve_orb(&profile, ProfileContext::Natal, conjunction, source, target).unwrap();
        assert_eq!(expected.limit_deg, 10.0);
        assert!(expected.contains(8.4796));
        assert!(expected.selected_rule_id.is_some());
        assert_eq!(expected.profile_code, code);
        assert!(!expected.candidates.is_empty());
        assert_eq!(
            resolve_orb(&profile, ProfileContext::Natal, conjunction, target, source)
                .unwrap()
                .limit_deg,
            10.0
        );
        profile.rules.reverse();
        assert_eq!(
            resolve_orb(&profile, ProfileContext::Natal, conjunction, source, target).unwrap(),
            expected
        );
        let sextile = aspect(&profile, "sextile");
        let ordinary = resolve_orb(&profile, ProfileContext::Natal, sextile, 4, 6).unwrap();
        assert_eq!(ordinary.limit_deg, 4.0);
        assert!(!ordinary.contains(4.000000000000001));
        assert!(ordinary.contains(4.0));
        assert!(ordinary.contains(3.9999999999999996));
        assert!(!ordinary.contains(f64::NAN));
    }
}

#[tokio::test]
async fn missing_families_conflicts_and_divergent_thresholds_are_checked() {
    let repo = repository().await;
    let original = snapshot(&repo, "traditional").await;
    let conjunction = aspect(&original, "conjunction");
    let mut profile = original.clone();
    let selected = resolve_orb(&profile, ProfileContext::Natal, conjunction, 1, 3).unwrap();
    let rule_id = selected.selected_rule_id.unwrap();
    let rule = profile.rules.iter_mut().find(|r| r.id == rule_id).unwrap();
    rule.orb_deg = 9.25;
    assert_eq!(
        resolve_orb(&profile, ProfileContext::Natal, conjunction, 3, 1)
            .unwrap()
            .limit_deg,
        9.25
    );
    let duplicate = profile
        .rules
        .iter()
        .find(|r| r.id == rule_id)
        .unwrap()
        .clone();
    profile.rules.push(duplicate.clone());
    assert!(resolve_orb(&profile, ProfileContext::Natal, conjunction, 1, 3).is_ok());
    profile.rules.last_mut().unwrap().orb_deg = 7.0;
    assert!(resolve_orb(&profile, ProfileContext::Natal, conjunction, 1, 3).is_err());
    let mut conflict = duplicate;
    conflict.id = -1;
    profile.rules.pop();
    profile.rules.push(conflict);
    assert!(validate_profile(&profile).is_err());
    let mut missing = original;
    missing.rules.retain(|r| {
        !(r.aspect_id == conjunction
            && r.calculation_context == "transit_to_natal"
            && r.source.body_type == ProfileBodyClass::Any
            && r.target.body_type == ProfileBodyClass::Any)
    });
    assert!(validate_profile(&missing).is_err());
}

#[tokio::test]
async fn natal_fallback_is_explicit_and_transits_keep_their_direction() {
    let repo = repository().await;
    let mut profile = snapshot(&repo, "modern").await;
    let id = aspect(&profile, "conjunction");
    let mut specific = profile
        .rules
        .iter()
        .find(|r| r.aspect_id == id && r.calculation_context == "transit_to_natal")
        .unwrap()
        .clone();
    specific.id = -1;
    specific.priority = i32::MAX;
    specific.source.body_type = ProfileBodyClass::Luminary;
    specific.source.chart_object_id = Some(1);
    specific.source.angle_point_id = None;
    specific.target.body_type = ProfileBodyClass::PersonalPlanet;
    specific.target.chart_object_id = Some(3);
    specific.target.angle_point_id = None;
    specific.orb_deg = 0.75;
    profile.rules.push(specific);
    assert_eq!(
        resolve_orb(&profile, ProfileContext::TransitToNatal, id, 1, 3)
            .unwrap()
            .selected_rule_id,
        Some(-1)
    );
    assert_ne!(
        resolve_orb(&profile, ProfileContext::TransitToNatal, id, 3, 1)
            .unwrap()
            .selected_rule_id,
        Some(-1)
    );
    profile.rules.retain(|r| r.aspect_id != id);
    let fallback = resolve_orb(&profile, ProfileContext::Natal, id, 4, 6).unwrap();
    assert!(fallback.fallback_definition_id.is_some());
    assert!(resolve_orb(&profile, ProfileContext::SkyToSky, id, 4, 6).is_err());
    profile.profile.allow_natal_definition_fallback = false;
    assert!(resolve_orb(&profile, ProfileContext::Natal, id, 4, 6).is_err());
}

#[tokio::test]
async fn loader_refuses_unknown_profile_or_revision() {
    let repo = repository().await;
    let profile = snapshot(&repo, "traditional").await;
    assert!(
        load_calculation_profile(&repo, profile.profile.reference_version_id, "missing")
            .await
            .is_err()
    );
    assert!(load_calculation_profile(&repo, -1, "traditional")
        .await
        .is_err());
}

struct LinkedFixture {
    identity: LinkedChartIdentity,
}

#[async_trait]
impl CandidateChartReader for LinkedFixture {
    async fn linked_chart_identity(&self, id: i32) -> Result<LinkedChartIdentity, RuntimeError> {
        assert_eq!(id, 42);
        Ok(self.identity.clone())
    }
}

struct CountingProfileReader<'a> {
    repository: &'a ReferenceRepository,
    calls: AtomicUsize,
}

#[async_trait]
impl CalculationProfileReader for CountingProfileReader<'_> {
    async fn calculation_profile(
        &self,
        version_id: i32,
        code: &str,
    ) -> Result<CalculationProfileSnapshot, RuntimeError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.repository.calculation_profile(version_id, code).await
    }
}

fn birth_request(
    version: i32,
    school: &str,
    precision: serde_json::Value,
) -> CandidateRequest<CandidateBirth> {
    serde_json::from_value(serde_json::json!({
        "subject_label": "B",
        "selection": {"astrology_profile": school, "reference_version_id": version,
            "interpretation_profile_code": "natal_basic", "predictive_profile_code": "daily"},
        "input": {"date": "2000-01-01", "precision": precision, "systems": {
            "zodiacal_reference_system": "tropical", "coordinate_reference_system": "geocentric",
            "house_system": "placidus"},
            "location": {"latitude_deg": 48.8566, "longitude_deg": 2.3522}}
    }))
    .unwrap()
}

#[tokio::test]
async fn candidate_birth_boundaries_preserve_selection_and_precision() {
    let repo = repository().await;
    let version = snapshot(&repo, "traditional")
        .await
        .profile
        .reference_version_id;
    let exact = serde_json::json!({"precision":"exact", "time":"12:00:00", "timezone":"UTC"});
    let traditional = birth_request(version, "traditional", exact.clone());
    let modern = birth_request(version, "modern", exact);
    let full = AstroEngineRequest::prepare_candidate(&repo, &traditional)
        .await
        .unwrap();
    let simplified = AstroSimplifiedNatalRequest::prepare_candidate(&repo, &modern)
        .await
        .unwrap();
    assert_eq!(full.request.subject_label, simplified.request.subject_label);
    assert_eq!(
        full.request.selection.interpretation_profile_code,
        simplified.request.selection.interpretation_profile_code
    );
    assert_eq!(
        full.request.selection.predictive_profile_code,
        simplified.request.selection.predictive_profile_code
    );
    assert_ne!(full.profile.profile.id, simplified.profile.profile.id);
    assert_eq!(
        full.precision.exact_utc.unwrap().to_rfc3339(),
        "2000-01-01T12:00:00+00:00"
    );
    let unknown = birth_request(
        version,
        "modern",
        serde_json::json!({"precision":"unknown"}),
    );
    let resolved = AstroSimplifiedNatalRequest::prepare_candidate(&repo, &unknown)
        .await
        .unwrap();
    assert!(resolved.precision.exact_utc.is_none());
    assert!(resolved.precision.civil_window.is_some());
    let approx = birth_request(
        version,
        "modern",
        serde_json::json!({
            "precision":"approximate", "time":"12:00:00", "timezone":"UTC"
        }),
    );
    let resolved = AstroSimplifiedNatalRequest::prepare_candidate(&repo, &approx)
        .await
        .unwrap();
    assert!(resolved.precision.exact_utc.is_none());
    assert!(resolved.precision.civil_window.is_some());
}

#[tokio::test]
async fn candidate_intervals_and_civil_ambiguities_are_checked() {
    let repo = repository().await;
    let version = snapshot(&repo, "traditional")
        .await
        .profile
        .reference_version_id;
    let make = |end: &str| {
        birth_request(
            version,
            "traditional",
            serde_json::json!({
                "precision":"approximate", "time":"12:00:00", "timezone":"UTC",
                "interval":{"start":"2000-01-01T00:00:00", "end":end}
            }),
        )
    };
    assert!(
        AstroEngineRequest::prepare_candidate(&repo, &make("2000-01-03T02:00:00"))
            .await
            .is_ok()
    );
    assert!(
        AstroEngineRequest::prepare_candidate(&repo, &make("2000-01-03T02:00:01"))
            .await
            .is_err()
    );
    let bad = make("2000-01-01T12:00:00");
    assert!(AstroEngineRequest::prepare_candidate(&repo, &bad)
        .await
        .is_err());
    let mut no_location = make("2000-01-02T00:00:00");
    no_location.input.location = None;
    assert!(AstroEngineRequest::prepare_candidate(&repo, &no_location)
        .await
        .is_err());
    assert!(
        AstroSimplifiedNatalRequest::prepare_candidate(&repo, &no_location)
            .await
            .is_ok()
    );
    let mut ambiguous = birth_request(
        version,
        "traditional",
        serde_json::json!({
            "precision":"exact", "time":"02:30:00", "timezone":"Europe/Paris"
        }),
    );
    ambiguous.input.date = chrono::NaiveDate::from_ymd_opt(2024, 10, 27).unwrap();
    assert!(AstroEngineRequest::prepare_candidate(&repo, &ambiguous)
        .await
        .is_err());
    if let astral_calculator::domain::CivilPrecision::Exact {
        utc_offset_seconds, ..
    } = &mut ambiguous.input.precision
    {
        *utc_offset_seconds = Some(7200);
    }
    assert!(AstroEngineRequest::prepare_candidate(&repo, &ambiguous)
        .await
        .is_ok());
}

#[test]
fn candidate_rejects_missing_or_incompatible_fields() {
    for precision in [
        serde_json::json!({"precision":"unknown", "time":"12:00:00"}),
        serde_json::json!({"precision":"exact", "time":"12:00:00", "timezone":"UTC",
            "interval":{"start":"2000-01-01T00:00:00","end":"2000-01-02T00:00:00"}}),
        serde_json::json!({"precision":"exact", "time":"12:00:00"}),
        serde_json::json!({"precision":"approximate", "timezone":"UTC"}),
    ] {
        assert!(
            serde_json::from_value::<astral_calculator::domain::CivilPrecision>(precision).is_err()
        );
    }
    assert!(
        serde_json::from_value::<astral_calculator::domain::CandidateSelection>(
            serde_json::json!({"reference_version_id":2})
        )
        .is_err()
    );
    assert!(
        serde_json::from_value::<astral_calculator::domain::CandidateSelection>(
            serde_json::json!({"reference_version_id":2,"astrology_profile":"invalid"})
        )
        .is_err()
    );
}

#[tokio::test]
async fn horoscope_checks_trusted_link_before_loading_calculation_profile() {
    let repo = repository().await;
    let version = snapshot(&repo, "traditional")
        .await
        .profile
        .reference_version_id;
    let reader = CountingProfileReader {
        repository: &repo,
        calls: AtomicUsize::new(0),
    };
    let charts = LinkedFixture {
        identity: LinkedChartIdentity {
            chart_calculation_id: 42,
            astrology_profile: AstrologyProfile::Traditional,
            reference_version_id: version,
        },
    };
    let request: CandidateRequest<HoroscopeCalculationRequest> = serde_json::from_value(serde_json::json!({
        "subject_label":"B",
        "selection":{"astrology_profile":"modern", "reference_version_id":version,
            "interpretation_profile_code":"natal_basic","predictive_profile_code":"daily"},
        "input":{"contract_version":"candidate", "service_code":"daily", "chart_calculation_id":"42",
            "period":{"date":"2026-06-07","timezone":"UTC"}, "slots":[]}
    })).unwrap();
    assert!(
        HoroscopeCalculationRequest::prepare_candidate(&reader, &charts, &request)
            .await
            .is_err()
    );
    assert_eq!(reader.calls.load(Ordering::SeqCst), 0);
    let mut matching = request;
    matching.selection.astrology_profile = AstrologyProfile::Traditional;
    matching.selection.reference_version_id += 1;
    assert!(
        HoroscopeCalculationRequest::prepare_candidate(&reader, &charts, &matching)
            .await
            .is_err()
    );
    assert_eq!(reader.calls.load(Ordering::SeqCst), 0);
    matching.selection.reference_version_id = version;
    let prepared = HoroscopeCalculationRequest::prepare_candidate(&reader, &charts, &matching)
        .await
        .unwrap();
    assert_eq!(prepared.linked_chart.chart_calculation_id, 42);
    assert_eq!(reader.calls.load(Ordering::SeqCst), 1);
}
