use axum::{body::Body, http::Request};
use serde_json::{json, Value};
use tower::ServiceExt;

use super::build_test_state;

fn simplified_request() -> Value {
    json!({
        "request_contract_version": "astro_simplified_natal_request_v2",
        "calculation_type": "natal",
        "request": {
            "selection": {"astrology_profile": "traditional", "reference_version_id": 2,
                "interpretation_profile_code": "natal_simplified"},
            "input": {"date": "2000-01-01",
                "precision": {"precision": "exact", "time": "12:00:00", "timezone": "UTC"},
                "location": {"latitude_deg": 48.8566, "longitude_deg": 2.3522},
                "systems": {"zodiacal_reference_system": "tropical",
                    "coordinate_reference_system": "geocentric", "house_system": "placidus"}}
        }
    })
}

async fn post(app: &axum::Router, payload: &Value) -> (u16, Value) {
    let response = app
        .clone()
        .oneshot(
            Request::post("/v1/internal/calculations/natal/simplified")
                .header("content-type", "application/json")
                .header("x-api-key", "date-test")
                .header("idempotency-key", "civil-date-contract")
                .header("x-window-resume-secret", "0123456789abcdef0123456789abcdef")
                .body(Body::from(payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status().as_u16();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn simplified_dates_reach_civil_deserialization_and_preserve_semantic_errors() {
    let mut state = build_test_state().await;
    state.config.api_key = Some("date-test".into());
    let mut request = simplified_request();
    let schema = "astro_simplified_natal_request_v2";
    assert!(state.schema_registry.validate(schema, &request).is_ok());
    let app = astral_calculator_http::build_app(state);
    for date in ["not-a-date", "2024-02-30"] {
        request["request"]["input"]["date"] = json!(date);
        let (status, body) = post(&app, &request).await;
        assert_eq!(status, 400, "{body}");
        assert_eq!(body["error"]["code"], "WINDOW_BAD_REQUEST", "{body}");
    }
    request["request"]["input"]["date"] = json!("2000-01-01");
    request["request"]["input"]["precision"] =
        json!({"precision":"unknown","timezone":"Europe/Atlantis"});
    let (status, body) = post(&app, &request).await;
    assert_eq!(status, 422, "{body}");
    assert_eq!(body["error"]["code"], "WINDOW_INVALID_TIMEZONE", "{body}");
}
