use axum::http::StatusCode;
use serde_json::{json, Value};

use super::gateway_natal_setup::{key, validate_schema, Harness, SECRET};

fn window_request(harness: &Harness) -> Value {
    let mut request = harness.request("traditional");
    request["birth"]["date"] = json!("2024-11-03");
    request["birth"]["location"] =
        json!({"latitude":40.7128,"longitude":-74.0060,"label":"New York"});
    request["birth"]["precision"] = json!({
        "precision":"approximate", "time":"01:15:00", "timezone":"America/New_York",
        "utc_offset_seconds":-14400,
        "interval":{"start":"2024-11-03T01:15:00","end":"2024-11-03T01:15:03"}
    });
    request
}

#[tokio::test]
async fn window_progress_resume_cross_access_and_completed_variations() {
    let harness = Harness::new().await;
    for school in ["traditional", "modern"] {
        let mut request = window_request(&harness);
        request["astrology_profile"] = json!(school);
        for variant in ["full", "simplified"] {
            for inspect in [false, true] {
                let path = format!(
                    "/v2/natal/{variant}/basic{}",
                    if inspect { "/inspect" } else { "" }
                );
                let id = key();
                let (status, first) = harness.post(&path, &request, &id, SECRET, false).await;
                assert_eq!(status, StatusCode::ACCEPTED, "{path}: {first}");
                validate_schema("natal_calculation_progress_v1.schema.json", &first);
                assert_eq!(first["resume_instruction"]["path"], path);
                assert!(first.get("result").is_none());
                assert!(first.get("reading").is_none());

                let wrong_secret = "fedcba9876543210fedcba9876543210";
                let (status, denied) = harness.post(&path, &request, &id, wrong_secret, true).await;
                assert_eq!(status, StatusCode::FORBIDDEN, "{denied}");
                let other = if variant == "full" {
                    "simplified"
                } else {
                    "full"
                };
                let other_path = format!("/v2/natal/{other}/basic");
                let (status, conflict) =
                    harness.post(&other_path, &request, &id, SECRET, true).await;
                assert_eq!(status, StatusCode::CONFLICT, "{conflict}");
                let mut changed = request.clone();
                changed["astrology_profile"] = json!(if school == "traditional" {
                    "modern"
                } else {
                    "traditional"
                });
                let (status, conflict) = harness.post(&path, &changed, &id, SECRET, true).await;
                assert_eq!(status, StatusCode::CONFLICT, "{conflict}");

                let (status, second) = harness.post(&path, &request, &id, SECRET, true).await;
                assert_eq!(status, StatusCode::ACCEPTED, "{second}");
                assert!(second["cursor"].as_u64().unwrap() > first["cursor"].as_u64().unwrap());
                validate_schema("natal_calculation_progress_v1.schema.json", &second);
                let (status, complete) = harness.post(&path, &request, &id, SECRET, true).await;
                assert_eq!(status, StatusCode::OK, "{complete}");
                validate_schema("natal_reading_response_v3.schema.json", &complete);
                assert_eq!(complete["reading_status"], "unavailable");
                assert!(complete.get("reading").is_none());
                assert!(complete.get("llm_request").is_none());
                assert_eq!(harness.calls(), 0);
                assert_eq!(harness.preparations(), 0);
                let result = &complete["calculation"]["result"];
                assert_eq!(result["facts"]["profile"][0], school);
                assert_eq!(
                    result["versions"]["product"],
                    if variant == "full" {
                        "natal"
                    } else {
                        "simplified"
                    }
                );
                assert_eq!(
                    result["versions"]["reference"],
                    request["reference_version_id"]
                );
                if variant == "simplified" {
                    assert!(result["simplified"]["facts"].is_array());
                    assert!(result["simplified"]["ambiguous_facts"].is_array());
                    assert!(!result["simplified"]["facts"].as_array().unwrap().is_empty());
                    assert!(result["simplified"]["facts"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|fact| fact["reliability"] == "stable_across_uncertainty_window"));
                } else {
                    assert!(result["simplified"].is_null());
                }
                assert_eq!(result["facts"]["observed_seconds"], 6);
                assert!(!result["facts"]["states"].as_object().unwrap().is_empty());
                assert!(!result["facts"]["measures"].as_object().unwrap().is_empty());
                let (status, replay) = harness.post(&path, &request, &id, SECRET, true).await;
                assert_eq!(status, StatusCode::OK, "{replay}");
                assert_eq!(replay["calculation"], complete["calculation"]);
                assert_eq!(harness.calls(), 0);
                assert_eq!(harness.preparations(), 0);
                harness.remove_window(&id).await;
            }
        }
    }
}

#[tokio::test]
async fn structurally_valid_wrong_civil_identity_is_rejected_by_both_consumers() {
    use super::gateway_natal_setup::gateway_at;
    use axum::{
        body::{to_bytes, Body},
        http::Request,
        routing::post,
        Json, Router,
    };
    use tower::ServiceExt;

    let db = sqlx::PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    use calculation_support::natal_identity::{fixture, IdentityCase};
    for (exact, case) in [
        (false, IdentityCase::WrongDay),
        (true, IdentityCase::WrongDay),
        (false, IdentityCase::MissingSecond),
        (false, IdentityCase::Fold),
    ] {
        let fixture = fixture(&db, exact, case).await;
        let response = fixture.response;
        assert_published_calculator_schema(&response);
        let stub = Router::new().fallback(post(move || {
            let response = response.clone();
            async move { Json(response) }
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move { axum::serve(listener, stub).await.unwrap() });
        let (gateway, calls) = gateway_at(url);
        let request = json!({
            "request_contract_version":"natal_reading_request_v3",
            "context":{"target_language_code":"fr","audience_level":"general"},
            "astrology_profile":"traditional","reference_version_id":fixture.requested["request"]["selection"]["reference_version_id"],
            "birth":{"date":fixture.requested["request"]["input"]["date"],"precision":fixture.requested_precision,
                "systems":fixture.requested["request"]["input"]["systems"]}
        });
        let response = gateway
            .oneshot(
                Request::post("/v2/natal/simplified/free")
                    .header("content-type", "application/json")
                    .header("idempotency-key", key())
                    .header("x-window-resume-secret", SECRET)
                    .body(Body::from(request.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            response.status(),
            if case == IdentityCase::Fold {
                StatusCode::OK
            } else {
                StatusCode::BAD_GATEWAY
            }
        );
        let _ = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        server.abort();
    }
    db.close().await;
}

#[test]
fn unknown_civil_day_is_bound_to_the_result() {
    let precision = astral_contracts::CivilPrecision::Unknown {
        timezone: Some("UTC".into()),
    };
    let first = 946_771_200_i64;
    let result = json!({
        "timezone":"UTC", "civil_window":{"start":"2000-01-02T00:00:00","end":"2000-01-03T00:00:00"},
        "window":[{"start":"2000-01-02T00:00:00Z","end":"2000-01-03T00:00:00Z"}],
        "facts":{"first_second":first,"last_second":first+86399,"observed_seconds":86400}
    });
    assert!(astral_contracts::natal::identity::matches_window(
        "2000-01-02",
        &precision,
        &result
    ));
    assert!(!astral_contracts::natal::identity::matches_window(
        "2000-01-01",
        &precision,
        &result
    ));
}

#[tokio::test]
async fn exact_sky_without_location_preserves_repeated_hour_offsets() {
    let harness = Harness::new().await;
    let mut request = harness.request("traditional");
    request["birth"]["date"] = json!("2024-11-03");
    request["birth"].as_object_mut().unwrap().remove("location");
    let mut seconds = Vec::new();
    for offset in [-14400, -18000] {
        request["birth"]["precision"] = json!({
            "precision":"exact", "time":"01:15:00", "timezone":"America/New_York",
            "utc_offset_seconds":offset
        });
        let (status, response) = harness
            .post(
                "/v2/natal/simplified/free/inspect",
                &request,
                &key(),
                SECRET,
                false,
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{response}");
        let facts = &response["calculation"]["facts"];
        assert_eq!(facts["scope"], "sky");
        let first = facts["data"]["first_second"].as_i64().unwrap();
        assert_eq!(facts["data"]["last_second"].as_i64(), Some(first));
        seconds.push(first);
    }
    assert_eq!(seconds[1] - seconds[0], 3600);
    assert_eq!(harness.calls(), 0);
    assert_eq!(harness.preparations(), 0);
}

fn assert_published_calculator_schema(response: &serde_json::Value) {
    use jsonschema::{Draft, JSONSchema};
    let mut options = JSONSchema::options();
    options.with_draft(Draft::Draft202012);
    for source in [
        astral_contracts::natal::FACTS_SCHEMA,
        astral_contracts::natal::STRUCTURED_SCHEMA,
        astral_contracts::natal::PROJECTION_SCHEMA,
    ] {
        let document: serde_json::Value = serde_json::from_str(source).unwrap();
        let id = document["$id"].as_str().unwrap().to_owned();
        options.with_document(id, document);
    }
    let schema = serde_json::from_str(astral_contracts::natal::SIMPLE_SCHEMA).unwrap();
    let validator = options.compile(&schema).unwrap();
    assert!(
        validator.is_valid(response),
        "response must satisfy the published schema"
    );
}
