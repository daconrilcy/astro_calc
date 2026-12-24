//! Tests jobs d'intégration : validation, hashing, idempotence logique.

use astral_llm_api::integration_routes::{calculate_job_expires_at, service_has_v1_orchestrator};
use astral_llm_application::IntegrationJobValidator;
use astral_llm_domain::integration::{IntegrationService, ServiceAvailability};
use astral_llm_domain::{CalculationMode, GenerationErrorCode};
use astral_llm_infra::canonical_json_hash::{canonical_json_hash, job_logical_payload};
use chrono::{Duration, TimeZone, Utc};
use serde_json::{json, Value};

fn catalog_services() -> Vec<IntegrationService> {
    let catalog: Value =
        serde_json::from_str(include_str!("../json_db/llm_integration_services.json")).unwrap();
    serde_json::from_value(catalog["data"].clone()).unwrap()
}

#[test]
fn calculation_catalog_examples_require_their_own_current_contract() {
    let validator = IntegrationJobValidator::new();
    let mut count = 0;
    for mut service in catalog_services() {
        assert!(
            service_has_v1_orchestrator(&service),
            "{}",
            service.service_code
        );
        if service.is_from_payload() {
            assert_eq!(
                service.service_request_contract,
                "integration_job_request_v1"
            );
            continue;
        }
        count += 1;
        let body = service.example_request_json.clone().unwrap();
        service.availability = ServiceAvailability::Active;
        validator
            .validate_job(&body, &service)
            .unwrap_or_else(|e| panic!("{}: {e}", service.service_code));
        for field in ["astrology_profile", "reference_version_id"] {
            let mut invalid = body.clone();
            let payload = &mut invalid["payload"];
            let object = if service.service_code.starts_with("natal_") {
                &mut payload["request"]["selection"]
            } else {
                payload
            };
            object.as_object_mut().unwrap().remove(field);
            assert!(
                validator.validate_job(&invalid, &service).is_err(),
                "{} {field}",
                service.service_code
            );
        }
        let mut invalid = body.clone();
        invalid["payload"]["secret_extra"] = json!("never-return-this-secret");
        let error = validator.validate_job(&invalid, &service).unwrap_err();
        assert_eq!(error.detail().code, GenerationErrorCode::InvalidInput);
        assert!(!format!("{:?}", error.detail()).contains("never-return-this-secret"));
        let mut old = body.clone();
        old["payload"]["request_contract_version"] = json!("obsolete_v1");
        assert_eq!(
            validator
                .validate_job(&old, &service)
                .unwrap_err()
                .detail()
                .code,
            GenerationErrorCode::SchemaValidationFailed
        );
        let mut wrong = service.clone();
        wrong.profile_code = "wrong_profile".into();
        assert!(!service_has_v1_orchestrator(&wrong));
        assert!(validator.validate_job(&body, &wrong).is_err());
    }
    assert_eq!(count, 11);
}

#[test]
fn natal_payload_rejects_unknown_nested_fields_and_conflicting_selection() {
    let validator = IntegrationJobValidator::new();
    let service = catalog_services()
        .into_iter()
        .find(|s| s.service_code == "natal_basic")
        .unwrap();
    let body = service.example_request_json.clone().unwrap();
    let mut invalid = body.clone();
    invalid["payload"]["request"]["input"]["precision"]["extra"] = json!("private");
    assert_eq!(
        validator
            .validate_job(&invalid, &service)
            .unwrap_err()
            .detail()
            .code,
        GenerationErrorCode::InvalidInput
    );
    let mut invalid = body;
    invalid["payload"]["request"]["selection"]["interpretation_profile_code"] =
        json!("natal_premium");
    assert_eq!(
        validator
            .validate_job(&invalid, &service)
            .unwrap_err()
            .detail()
            .code,
        GenerationErrorCode::SchemaValidationFailed
    );
}

#[test]
fn calculation_reading_adapters_accept_current_inputs_and_reject_windows() {
    let simplified = catalog_services()
        .into_iter()
        .find(|service| service.service_code == "natal_simplified")
        .unwrap()
        .example_request_json
        .unwrap();
    let mut payload = simplified["payload"].clone();
    astral_llm_application::validate_simplified_calculation_request(&payload).unwrap();
    payload["request_contract_version"] = json!("astro_simplified_natal_request_v1");
    assert!(astral_llm_application::validate_simplified_calculation_request(&payload).is_err());

    let engine = json!({
        "response_contract_version": "astro_engine_response_v2",
        "calculation_result": { "status": "completed" },
        "audit_payload": { "contract_version": "natal_structured_v14", "payload": {} }
    });
    astral_llm_application::validate_engine_response(&engine).unwrap();
    let window = json!({
        "response_contract_version": "astro_engine_response_v2",
        "status": "complete", "result": {}
    });
    assert!(astral_llm_application::validate_engine_response(&window).is_err());
}

fn sample_simplified_service() -> IntegrationService {
    IntegrationService {
        service_code: "natal_simplified".into(),
        profile_code: "natal_simplified".into(),
        product_code: "natal_prompter".into(),
        label_fr: "Test".into(),
        description_fr: "Test".into(),
        orchestration_mode: "unified_from_birth".into(),
        orchestration_mode_typed: None,
        calculation_mode: CalculationMode::SimplifiedNatal,
        service_request_contract: "integration_job_request_v2".into(),
        payload_contract: "astro_simplified_natal_request_v2".into(),
        service_response_contract: "integration_job_status_v2".into(),
        public_request_contract: None,
        calculator_request_contract: None,
        llm_request_contract: None,
        public_response_contract: None,
        calculation_output_contract: Some("astro_simplified_natal_response_v2".into()),
        reading_output_contract: "generate_reading_response_v1".into(),
        sync_endpoint: None,
        async_endpoint: "POST /v1/jobs".into(),
        supports_async: true,
        supports_sync_legacy: true,
        supports_mercure: false,
        availability: ServiceAvailability::Active,
        example_request_json: None,
        sort_order: 1,
    }
}

fn from_payload_service() -> IntegrationService {
    IntegrationService {
        service_code: "natal_basic_from_payload".into(),
        profile_code: "natal_basic".into(),
        product_code: "natal_prompter".into(),
        label_fr: "Test".into(),
        description_fr: "Test".into(),
        orchestration_mode: "interpretation_only".into(),
        orchestration_mode_typed: None,
        calculation_mode: CalculationMode::None,
        service_request_contract: "integration_job_request_v1".into(),
        payload_contract: "generate_reading_request_v1".into(),
        service_response_contract: "integration_job_status_v1".into(),
        public_request_contract: None,
        calculator_request_contract: None,
        llm_request_contract: None,
        public_response_contract: None,
        calculation_output_contract: None,
        reading_output_contract: "generate_reading_response_v1".into(),
        sync_endpoint: None,
        async_endpoint: "POST /v1/jobs".into(),
        supports_async: true,
        supports_sync_legacy: true,
        supports_mercure: false,
        availability: ServiceAvailability::Deprecated,
        example_request_json: None,
        sort_order: 2,
    }
}

fn unsupported_active_service() -> IntegrationService {
    IntegrationService {
        service_code: "solar_return".into(),
        profile_code: "natal_basic".into(),
        product_code: "natal_prompter".into(),
        label_fr: "Test".into(),
        description_fr: "Test".into(),
        orchestration_mode: "unsupported".into(),
        orchestration_mode_typed: None,
        calculation_mode: CalculationMode::FullNatal,
        service_request_contract: "integration_job_request_v1".into(),
        payload_contract: "astro_engine_request_v1".into(),
        service_response_contract: "integration_job_status_v1".into(),
        public_request_contract: None,
        calculator_request_contract: None,
        llm_request_contract: None,
        public_response_contract: None,
        calculation_output_contract: Some("astro_engine_response_v1".into()),
        reading_output_contract: "generate_reading_response_v1".into(),
        sync_endpoint: None,
        async_endpoint: "POST /v1/jobs".into(),
        supports_async: true,
        supports_sync_legacy: false,
        supports_mercure: false,
        availability: ServiceAvailability::Active,
        example_request_json: None,
        sort_order: 99,
    }
}

#[test]
fn job_logical_hash_differs_on_user_language() {
    let a = serde_json::json!({
        "service_code": "natal_simplified",
        "payload": { "birth": { "date": "1990-01-01" } },
        "user_language": "fr",
        "audience_level": "beginner"
    });
    let mut b = a.clone();
    b["user_language"] = serde_json::json!("en");
    assert_ne!(
        canonical_json_hash(&job_logical_payload(&a)),
        canonical_json_hash(&job_logical_payload(&b))
    );
}

#[test]
fn job_logical_hash_stable_on_key_order() {
    let a = serde_json::json!({
        "service_code": "natal_simplified",
        "payload": { "z": 1, "a": 2 },
        "user_language": "fr",
        "audience_level": "beginner"
    });
    let b = serde_json::json!({
        "audience_level": "beginner",
        "service_code": "natal_simplified",
        "user_language": "fr",
        "payload": { "a": 2, "z": 1 }
    });
    assert_eq!(
        canonical_json_hash(&job_logical_payload(&a)),
        canonical_json_hash(&job_logical_payload(&b))
    );
}

#[test]
fn job_ttl_uses_configured_hours() {
    let now = Utc.with_ymd_and_hms(2026, 6, 6, 12, 0, 0).unwrap();

    assert_eq!(calculate_job_expires_at(now, 24), now + Duration::hours(24));
    assert_eq!(
        calculate_job_expires_at(now, 168),
        now + Duration::hours(168)
    );
    assert_eq!(calculate_job_expires_at(now, 0), now + Duration::hours(1));
}

#[test]
fn job_persistence_defines_terminal_purge_query() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
        .canonicalize()
        .unwrap();
    let source = std::fs::read_to_string(
        root.join("astral_llm/crates/astral_llm_infra/src/job_persistence.rs"),
    )
    .unwrap();

    assert!(source.contains("pub async fn purge_expired_terminal_jobs"));
    assert!(source.contains("DELETE FROM llm_jobs"));
    assert!(source.contains("expires_at < NOW()"));
    for status in [
        "completed",
        "failed",
        "safety_rejected",
        "cancelled",
        "expired",
    ] {
        assert!(
            source.contains(status),
            "missing purge terminal status: {status}"
        );
    }
}

#[test]
fn from_payload_gate_rejects_profile_mismatch() {
    let mut service = from_payload_service();
    service.availability = ServiceAvailability::Active;
    let payload = serde_json::json!({
            "product_context": {
                "interpretation_profile_code": "natal_premium"
            },
            "astro_result": {
                "contract_version": "natal_structured_v14",
                "chart_type": "natal",
                "data": {}
            }
    });
    let err = IntegrationJobValidator::validate_from_payload_profile_gate(&service, &payload)
        .unwrap_err();
    assert_eq!(
        err.detail().code,
        GenerationErrorCode::SchemaValidationFailed
    );
}

#[test]
fn envelope_service_code_must_match_catalogue_service() {
    let validator = IntegrationJobValidator::new();
    let service = catalog_services()
        .into_iter()
        .find(|service| service.service_code == "natal_basic")
        .unwrap();
    let mut body = service.example_request_json.clone().unwrap();
    body["service_code"] = json!("natal_premium");

    let err = validator.validate_job(&body, &service).unwrap_err();
    assert_eq!(err.detail().code, GenerationErrorCode::InvalidInput);
    assert_eq!(
        err.detail().message,
        "service_code does not match catalogue service"
    );
}

#[test]
fn unversioned_job_envelope_requires_migration() {
    let service = catalog_services()
        .into_iter()
        .find(|service| service.service_code == "natal_basic")
        .unwrap();
    let mut body = service.example_request_json.clone().unwrap();
    body.as_object_mut().unwrap().remove("contract_version");
    let error = IntegrationJobValidator::new()
        .validate_job(&body, &service)
        .unwrap_err();
    assert_eq!(
        error.detail().code,
        GenerationErrorCode::SchemaValidationFailed
    );
    assert_eq!(error.detail().message, "job envelope migration required");
}

#[test]
fn active_service_without_v1_orchestrator_is_not_executable() {
    assert!(service_has_v1_orchestrator(&sample_simplified_service()));

    let mut from_payload = from_payload_service();
    from_payload.availability = ServiceAvailability::Active;
    assert!(service_has_v1_orchestrator(&from_payload));

    assert!(!service_has_v1_orchestrator(&unsupported_active_service()));
}

#[test]
fn deprecated_service_not_submittable() {
    let service = from_payload_service();
    assert!(!service.availability.is_submittable());
}

#[test]
fn simplified_envelope_requires_service_code() {
    let validator = IntegrationJobValidator::new();
    let service = sample_simplified_service();
    let body = serde_json::json!({
        "contract_version": "integration_job_request_v2",
        "payload": {},
        "user_language": "fr"
    });
    let err = validator.validate_job(&body, &service).unwrap_err();
    assert_eq!(err.detail().code, GenerationErrorCode::InvalidInput);
}

#[test]
fn engine_reading_current_minimal_response() {
    use astral_llm_application::{build_reading_request_from_engine, validate_engine_response};
    let engine = json!({
        "response_contract_version": "astro_engine_response_v2",
        "calculation_result": { "status": "completed" },
        "audit_payload": { "contract_version": "natal_structured_v14", "payload": {} }
    });
    validate_engine_response(&engine).expect("valid engine response");
    let req = build_reading_request_from_engine(
        &engine,
        "natal_basic",
        "fr",
        astral_llm_domain::generation_request::AudienceLevel::Beginner,
        None,
        None,
    )
    .expect("build reading request");
    assert_eq!(
        req.product_context.interpretation_profile_code.as_deref(),
        Some("natal_basic")
    );
    assert_eq!(req.astro_result.contract_version, "natal_structured_v14");
}
