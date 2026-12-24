use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use serde_json::{json, Value};
use tower::ServiceExt;

use super::calculation_facts_http::{
    alias, assert_no_internal_data, assert_ok, post, HttpSetup, FACTS, NATAL,
};

async fn get(app: &Router, path: &str, key: Option<&str>) -> (StatusCode, Value) {
    let mut request = Request::get(path);
    if let Some(key) = key {
        request = request.header("x-api-key", key);
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn assert_error(status: StatusCode, body: &Value, expected: StatusCode, code: &str) {
    assert_eq!(status, expected, "{body}");
    assert_eq!(body["error"]["code"], code, "{body}");
    assert_no_internal_data(body);
}

async fn chart_count(setup: &HttpSetup, label: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM astral_chart_calculations WHERE subject_label = $1")
        .bind(label)
        .fetch_one(&setup.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn p8_caps_discovery_and_validation() {
    let setup = HttpSetup::new().await;
    let (status, contracts) = get(&setup.app, "/v1/contracts", None).await;
    assert_ok(status, &contracts);
    assert_no_internal_data(&contracts);
    let (status, body) = get(&setup.app, "/v1/reference/status", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    let (status, reference) = get(&setup.app, "/v1/reference/status", Some(&setup.key)).await;
    assert_ok(status, &reference);
    let capabilities = &reference["capabilities"];
    assert_eq!(contracts["capabilities"], *capabilities);
    assert_eq!(
        capabilities["calculation_types"],
        json!(["natal", "horoscope_daily_natal", "horoscope_period_natal"])
    );
    assert_eq!(capabilities["ephemeris"]["enabled"], true);
    assert!(!capabilities["ephemeris"]["coverage"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(!capabilities["ephemeris"]["probes"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(capabilities["astrology_profiles"].as_array().unwrap().len() >= 2);
    for school in ["traditional", "modern"] {
        assert!(capabilities["astrology_profiles"]
            .as_array()
            .unwrap()
            .contains(&json!({"reference_version_id": setup.version, "profile_code": school})));
    }
    for (field, value) in [
        ("zodiacal_reference_systems", "tropical"),
        ("coordinate_reference_systems", "geocentric"),
        ("house_systems", "placidus"),
    ] {
        assert!(capabilities["systems"][field]
            .as_array()
            .unwrap()
            .contains(&json!(value)));
    }
    assert_eq!(
        capabilities["time_precisions"],
        json!(["exact", "approximate", "unknown"])
    );
    let label = uuid::Uuid::new_v4().to_string();
    let before = chart_count(&setup, &label).await;
    let mut input = setup.natal("traditional", false);
    input["request"]["subject_label"] = json!(label);
    let validate = "/v1/internal/calculations/validate";
    let validation =
        |payload: Value| json!({"schema_version": "astro_engine_request_v2", "payload": payload});
    let (status, body) = setup.post(validate, &validation(input.clone())).await;
    assert_ok(status, &body);
    assert_eq!(body["valid"], true);
    let mut synastry = input.clone();
    synastry["calculation_type"] = json!("synastry");
    setup
        .registry
        .validate("astro_engine_request_v2", &synastry)
        .unwrap();
    for path in [validate.to_owned(), alias(validate)] {
        let (status, body) = setup.post(&path, &validation(synastry.clone())).await;
        assert_error(
            status,
            &body,
            StatusCode::UNPROCESSABLE_ENTITY,
            "CALCULATION_TYPE_UNSUPPORTED",
        );
    }
    assert!(!capabilities["systems"]["zodiacal_reference_systems"]
        .as_array()
        .unwrap()
        .contains(&json!("sidereal")));
    assert!(!capabilities["systems"]["coordinate_reference_systems"]
        .as_array()
        .unwrap()
        .contains(&json!("heliocentric")));
    for path in [NATAL.to_owned(), FACTS.to_owned(), alias(NATAL)] {
        let (status, body) = setup.post(&path, &synastry).await;
        assert_error(
            status,
            &body,
            StatusCode::UNPROCESSABLE_ENTITY,
            "CALCULATION_TYPE_UNSUPPORTED",
        );
    }
    let mut invalid = input.clone();
    invalid["request"]["input"]["unexpected"] = json!(true);
    let (status, body) = setup.post(validate, &validation(invalid)).await;
    assert_error(
        status,
        &body,
        StatusCode::BAD_REQUEST,
        "INVALID_REQUEST_STRUCTURE",
    );
    let (status, body) = post(&setup.app, validate, &validation(input), None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert_eq!(before, chart_count(&setup, &label).await);
}

#[cfg(feature = "swisseph-engine")]
#[tokio::test]
async fn p8_caps_reject_unavailable_inputs_without_persistence() {
    let setup = HttpSetup::new().await;
    let label = uuid::Uuid::new_v4().to_string();
    let before = chart_count(&setup, &label).await;
    let mut base = setup.natal("traditional", false);
    base["request"]["subject_label"] = json!(label);
    let mut cases = Vec::new();
    let mut outside = base.clone();
    outside["request"]["input"]["date"] = json!("1750-01-01");
    cases.push((outside, "EPHEMERIS_OUT_OF_RANGE", "date"));
    let mut polar = base.clone();
    polar["request"]["input"]["location"] = json!({"latitude_deg": 69.65, "longitude_deg": 18.96});
    cases.push((polar, "INVALID_HOUSE_GEOMETRY", "location"));
    for (field, value) in [
        ("zodiacal_reference_system", "unsupported"),
        ("zodiacal_reference_system", "sidereal"),
        ("coordinate_reference_system", "heliocentric"),
    ] {
        let mut system = base.clone();
        system["request"]["input"]["systems"][field] = json!(value);
        cases.push((system, "UNSUPPORTED_REFERENCE_SYSTEM", "systems"));
    }
    let mut gap = base.clone();
    gap["request"]["input"]["date"] = json!("2024-03-10");
    gap["request"]["input"]["precision"] =
        json!({"precision":"exact", "time":"02:30:00", "timezone":"America/New_York"});
    cases.push((gap, "INVALID_CIVIL_TIME", "precision"));
    let mut fold = base;
    fold["request"]["input"]["date"] = json!("2024-11-03");
    fold["request"]["input"]["precision"] =
        json!({"precision":"exact", "time":"01:30:00", "timezone":"America/New_York"});
    cases.push((fold, "INVALID_CIVIL_TIME", "precision"));
    for (input, code, field) in cases {
        setup
            .registry
            .validate("astro_engine_request_v2", &input)
            .unwrap();
        let validation = json!({"schema_version": "astro_engine_request_v2", "payload": input});
        let (status, body) = setup
            .post("/v1/internal/calculations/validate", &validation)
            .await;
        assert_error(status, &body, StatusCode::UNPROCESSABLE_ENTITY, code);
        assert_eq!(body["error"]["details"]["field"], field, "{body}");
        let input = &validation["payload"];
        let (status, body) = setup.post(FACTS, &input).await;
        assert_error(status, &body, StatusCode::UNPROCESSABLE_ENTITY, code);
        assert_eq!(body["error"]["details"]["field"], field, "{body}");
        assert!(body["error"]["details"]["action"].is_string(), "{body}");
    }
    let mut whole_sign = setup.natal("traditional", false);
    whole_sign["request"]["subject_label"] = json!(label);
    whole_sign["request"]["input"]["location"] =
        json!({"latitude_deg": 69.65, "longitude_deg": 18.96});
    whole_sign["request"]["input"]["systems"]["house_system"] = json!("whole_sign");
    let validation = json!({"schema_version": "astro_engine_request_v2", "payload": whole_sign});
    let (status, body) = setup
        .post("/v1/internal/calculations/validate", &validation)
        .await;
    assert_ok(status, &body);
    assert_eq!(before, chart_count(&setup, &label).await);
    let (status, body) = setup.post(FACTS, &validation["payload"]).await;
    assert_ok(status, &body);
    let references = astral_calculator::infra::db::reference_repository::ReferenceRepository::new(
        setup.pool.clone(),
    );
    let whole_sign_id = references
        .house_systems()
        .await
        .unwrap()
        .into_iter()
        .find(|system| system.code == "whole_sign")
        .unwrap()
        .id;
    assert_eq!(body["input"]["house_system_id"], whole_sign_id);
    assert_eq!(before + 1, chart_count(&setup, &label).await);
}

#[cfg(not(feature = "swisseph-engine"))]
#[tokio::test]
async fn p8_caps_without_swiss() {
    let setup = HttpSetup::new().await;
    let (status, reference) = get(&setup.app, "/v1/reference/status", Some(&setup.key)).await;
    assert_ok(status, &reference);
    assert_eq!(reference["capabilities"]["ephemeris"]["enabled"], false);
    assert_eq!(reference["capabilities"]["calculation_types"], json!([]));
    let label = uuid::Uuid::new_v4().to_string();
    let before = chart_count(&setup, &label).await;
    let mut input = setup.natal("traditional", false);
    input["request"]["subject_label"] = json!(label);
    let validation = json!({"schema_version": "astro_engine_request_v2", "payload": input});
    for (path, body) in [
        ("/v1/internal/calculations/validate", &validation),
        (NATAL, &validation["payload"]),
        (FACTS, &validation["payload"]),
    ] {
        let (status, result) = setup.post(path, body).await;
        assert_error(
            status,
            &result,
            StatusCode::SERVICE_UNAVAILABLE,
            "EPHEMERIS_UNAVAILABLE",
        );
    }
    assert_eq!(before, chart_count(&setup, &label).await);
}
