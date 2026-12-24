use std::sync::Arc;

use astral_calculator::astrology::ephemeris::SwissEphemerisEngine;
use astral_calculator::bootstrap::db::connect_from_env;
use astral_calculator::bootstrap::env::{ephemeris_path_from_env, runtime_options_from_env};
use astral_calculator::features::horoscope::{
    normalize_horoscope_period_request_utc, HoroscopePeriodCalculationRequest,
};
use astral_calculator::runtime::build_runtime_service;
use astral_calculator_http::{
    build_app, config::AppConfig, schema_registry::SchemaRegistry, state::AppState,
};

mod calculation_projection_cases;
mod http_ephemeris_sources;

async fn build_test_state() -> AppState {
    dotenvy::dotenv().ok();
    let pool = connect_from_env()
        .await
        .expect("DATABASE_URL and PostgreSQL are required for astral_calculator_http_tests");
    let config = AppConfig::from_env();
    let ephemeris = SwissEphemerisEngine::new(ephemeris_path_from_env());
    let service = build_runtime_service(pool.clone(), ephemeris, runtime_options_from_env());
    let schema_registry = SchemaRegistry::from_dir(&config.schemas_dir)
        .expect("schema registry must load for astral_calculator_http_tests");

    AppState {
        config,
        pool,
        service: Arc::new(service),
        schema_registry: Arc::new(schema_registry),
    }
}

#[test]
fn horoscope_period_calculator_request_normalizes_utc_fields() {
    let request: HoroscopePeriodCalculationRequest = serde_json::from_value(serde_json::json!({
        "contract_version": "horoscope_period_calculation_request",
        "service_code": "horoscope_basic_next_7_days_natal",
        "chart_calculation_id": "123",
        "period_resolution": {
            "period_profile_code": "next_7_days",
            "anchor_date": "2026-06-07",
            "timezone": "Europe/Paris",
            "start_datetime_local": "2026-06-07T00:00:00",
            "end_datetime_local": "2026-06-14T00:00:00",
            "start_datetime_utc": "2026-06-07T00:00:00+02:00",
            "end_datetime_utc": "2026-06-14T00:00:00+02:00",
            "end_exclusive": true,
            "duration_days": 7,
            "included_dates": ["2026-06-07"],
            "included_days": []
        },
        "scan_plan": {
            "scan_profile_code": "daily_noon_7_days",
            "granularity": "daily_noon",
            "snapshot_count": 1,
            "snapshots": [
                { "snapshot_key": "2026-06-07:noon", "date": "2026-06-07", "reference_time_local": "12:00", "reference_datetime_local": "2026-06-07T12:00:00", "reference_datetime_utc": "2026-06-07T12:00:00+02:00" }
            ]
        }
    }))
    .unwrap();

    let normalized = normalize_horoscope_period_request_utc(request).unwrap();
    assert_eq!(
        normalized.period_resolution["start_datetime_utc"],
        serde_json::json!("2026-06-06T22:00:00+00:00")
    );
    assert_eq!(
        normalized.period_resolution["end_datetime_utc"],
        serde_json::json!("2026-06-13T22:00:00+00:00")
    );
    assert_eq!(
        normalized.scan_plan.snapshots[0].reference_datetime_utc,
        "2026-06-07T10:00:00+00:00"
    );
}

#[test]
fn horoscope_period_calculator_request_rejects_duplicate_snapshot_keys() {
    let mut request = period_calculator_request();
    request.scan_plan.snapshots[1].snapshot_key =
        request.scan_plan.snapshots[0].snapshot_key.clone();

    let err = normalize_horoscope_period_request_utc(request).unwrap_err();
    assert!(err.contains("snapshot_key must be unique"));
}

#[test]
fn horoscope_period_calculator_request_rejects_snapshot_outside_period() {
    let mut request = period_calculator_request();
    request.scan_plan.snapshots[0].reference_datetime_utc = "2026-06-14T00:00:00+00:00".to_string();

    let err = normalize_horoscope_period_request_utc(request).unwrap_err();
    assert!(err.contains("snapshot outside period"));
}

#[test]
fn horoscope_period_rejects_invalid_end() {
    let mut request = period_calculator_request();
    request.period_resolution["end_datetime_utc"] = serde_json::json!("2026-06-06T22:00:00+00:00");
    assert!(normalize_horoscope_period_request_utc(request)
        .unwrap_err()
        .contains("period end"));
}

fn period_calculator_request() -> HoroscopePeriodCalculationRequest {
    serde_json::from_value(serde_json::json!({
        "contract_version": "horoscope_period_calculation_request",
        "service_code": "horoscope_basic_next_7_days_natal",
        "chart_calculation_id": "123",
        "period_resolution": {
            "period_profile_code": "next_7_days",
            "anchor_date": "2026-06-07",
            "timezone": "Europe/Paris",
            "start_datetime_local": "2026-06-07T00:00:00",
            "end_datetime_local": "2026-06-14T00:00:00",
            "start_datetime_utc": "2026-06-06T22:00:00+00:00",
            "end_datetime_utc": "2026-06-13T22:00:00+00:00",
            "end_exclusive": true,
            "duration_days": 7,
            "included_dates": ["2026-06-07","2026-06-08","2026-06-09","2026-06-10","2026-06-11","2026-06-12","2026-06-13"],
            "included_days": []
        },
        "scan_plan": {
            "scan_profile_code": "daily_noon_7_days",
            "granularity": "daily_noon",
            "snapshot_count": 7,
            "snapshots": [
                { "snapshot_key": "2026-06-07:noon", "date": "2026-06-07", "reference_time_local": "12:00", "reference_datetime_local": "2026-06-07T12:00:00", "reference_datetime_utc": "2026-06-07T10:00:00+00:00" },
                { "snapshot_key": "2026-06-08:noon", "date": "2026-06-08", "reference_time_local": "12:00", "reference_datetime_local": "2026-06-08T12:00:00", "reference_datetime_utc": "2026-06-08T10:00:00+00:00" },
                { "snapshot_key": "2026-06-09:noon", "date": "2026-06-09", "reference_time_local": "12:00", "reference_datetime_local": "2026-06-09T12:00:00", "reference_datetime_utc": "2026-06-09T10:00:00+00:00" },
                { "snapshot_key": "2026-06-10:noon", "date": "2026-06-10", "reference_time_local": "12:00", "reference_datetime_local": "2026-06-10T12:00:00", "reference_datetime_utc": "2026-06-10T10:00:00+00:00" },
                { "snapshot_key": "2026-06-11:noon", "date": "2026-06-11", "reference_time_local": "12:00", "reference_datetime_local": "2026-06-11T12:00:00", "reference_datetime_utc": "2026-06-11T10:00:00+00:00" },
                { "snapshot_key": "2026-06-12:noon", "date": "2026-06-12", "reference_time_local": "12:00", "reference_datetime_local": "2026-06-12T12:00:00", "reference_datetime_utc": "2026-06-12T10:00:00+00:00" },
                { "snapshot_key": "2026-06-13:noon", "date": "2026-06-13", "reference_time_local": "12:00", "reference_datetime_local": "2026-06-13T12:00:00", "reference_datetime_utc": "2026-06-13T10:00:00+00:00" }
            ]
        }
    }))
    .unwrap()
}

async fn spawn_test_server(state: AppState) -> String {
    let app = build_app(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("http://{addr}")
}

#[tokio::test]
async fn health_live_ok_without_readiness_checks() {
    let state = build_test_state().await;
    let base = spawn_test_server(state).await;
    let client = reqwest::Client::new();
    let response = client
        .get(format!("{base}/health/live"))
        .send()
        .await
        .expect("request");
    assert!(response.status().is_success());
}

#[tokio::test]
async fn calculation_routes_use_current_contracts_and_reject_retired_requests() {
    let mut state = build_test_state().await;
    state.config.api_key = Some("http-recipe-key".into());
    let version: i32 = sqlx::query_scalar(
        "SELECT id FROM astral_reference_versions WHERE version='calculation_2026_v1'",
    )
    .fetch_one(&state.pool)
    .await
    .unwrap();
    let base = spawn_test_server(state).await;
    let client = reqwest::Client::new();
    let body = serde_json::json!({
        "request_contract_version":"astro_engine_request_v2", "calculation_type":"natal",
        "request":{"subject_label":null,
            "selection":{"astrology_profile":"traditional","reference_version_id":version,"interpretation_profile_code":"natal_basic"},
            "input":{"date":"2000-01-01","precision":{"precision":"exact","time":"12:00:00","timezone":"UTC"},
                "location":{"latitude_deg":48.8566,"longitude_deg":2.3522},
                "systems":{"zodiacal_reference_system":"tropical","coordinate_reference_system":"geocentric","house_system":"placidus"}}},
        "projection_level":"compact","language_code":"fr"
    });
    for prefix in ["/v1/internal/calculations", "/v1/calculations"] {
        let response = client
            .post(format!("{base}{prefix}/natal"))
            .header("x-api-key", "http-recipe-key")
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        let result: serde_json::Value = response.json().await.unwrap();
        assert_eq!(
            result["response_contract_version"],
            "astro_engine_response_v2"
        );
        assert_eq!(
            result["facts"]["provenance"]["astrology_profile"],
            "traditional"
        );
        let retired = client
            .post(format!("{base}{prefix}/natal"))
            .header("x-api-key", "http-recipe-key")
            .json(&serde_json::json!({"request_contract_version":"astro_engine_request_v1"}))
            .send()
            .await
            .unwrap();
        assert_eq!(retired.status(), 422);
        let error: serde_json::Value = retired.json().await.unwrap();
        assert_eq!(error["error"]["code"], "CONTRACT_MIGRATION_REQUIRED");
    }
}

#[tokio::test]
async fn contracts_and_authentication_expose_only_current_versions() {
    let mut state = build_test_state().await;
    state.config.api_key = Some("http-recipe-key".into());
    let base = spawn_test_server(state).await;
    let client = reqwest::Client::new();
    let contracts: serde_json::Value = client
        .get(format!("{base}/v1/contracts"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(contracts["contracts"]["astro_engine_request_v2"].is_string());
    assert!(contracts["contracts"]
        .get("astro_engine_request_v1")
        .is_none());
    assert_eq!(
        client
            .get(format!("{base}/v1/schemas/astro_engine_request_v1"))
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    assert_eq!(
        client
            .post(format!("{base}/v1/internal/calculations/validate"))
            .json(&serde_json::json!({}))
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
}

mod civil_date_contract;
