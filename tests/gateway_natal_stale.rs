use std::sync::atomic::Ordering;

use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
    routing::post,
    Json, Router,
};
use serde_json::json;
use tower::ServiceExt;

use super::gateway_natal_setup::{gateway_at, key, SECRET};

#[tokio::test]
async fn stale_success_and_mislabelled_progress_are_rejected() {
    for upstream in [
        (
            StatusCode::ACCEPTED,
            json!({"contract_version":"calculation_progress_v1","status":"progress","cursor":1,"total":2,"resume":true,
                "resume_instruction":{"method":"POST","path":"/v1/internal/calculations/natal",
                    "body":"unchanged","headers":["idempotency-key","x-window-resume-secret","x-window-resume"],
                    "resume_header_value":"true"}}),
        ),
        (
            StatusCode::OK,
            json!({"response_contract_version":"astro_engine_response_v1"}),
        ),
        (
            StatusCode::OK,
            json!({"contract_version":"calculation_progress_v1","status":"progress","cursor":1,"total":2}),
        ),
        (
            StatusCode::ACCEPTED,
            json!({"response_contract_version":"astro_engine_response_v2"}),
        ),
        (
            StatusCode::ACCEPTED,
            json!({
                "contract_version":"calculation_progress_v1", "status":"progress",
                "cursor":2, "total":6, "resume":true,
                "resume_instruction":{"method":"POST","path":"/v1/internal/calculations/natal",
                    "body":"unchanged","headers":["idempotency-key","x-window-resume-secret","x-window-resume"],
                    "resume_header_value":"true"},
                "result":{"status":"complete"}
            }),
        ),
    ] {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let stub = Router::new().route(
            "/v1/internal/calculations/natal",
            post(move || {
                let (status, body) = upstream.clone();
                async move { (status, Json(body)) }
            }),
        );
        let server = tokio::spawn(async move { axum::serve(listener, stub).await.unwrap() });
        let (app, calls) = gateway_at(url);
        let body = json!({
            "request_contract_version":"natal_reading_request_v3",
            "context":{"target_language_code":"fr","audience_level":"general"},
            "astrology_profile":"traditional","reference_version_id":1,
            "birth":{"date":"2000-01-01","precision":{"precision":"exact","time":"12:00:00","timezone":"UTC"},
                "location":{"latitude":48.8566,"longitude":2.3522},
                "systems":{"zodiacal_reference_system":"tropical","coordinate_reference_system":"geocentric","house_system":"placidus"}}
        });
        let response = app
            .oneshot(
                Request::post("/v2/natal/full/free")
                    .header("content-type", "application/json")
                    .header("idempotency-key", key())
                    .header("x-window-resume-secret", SECRET)
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert!(!String::from_utf8_lossy(&body).contains(SECRET));
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        server.abort();
    }
}

#[tokio::test]
async fn calculator_error_codes_survive_without_upstream_secrets() {
    for status in [400, 403, 409, 422, 429, 500, 503, 504] {
        let expected = StatusCode::from_u16(status).unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let stub = Router::new().route(
            "/v1/internal/calculations/natal",
            post(move || async move {
                (
                    expected,
                    Json(json!({"error":{"code":"CALCULATION_REJECTED","message":SECRET,"details":{"field":"location","action":SECRET}}})),
                )
            }),
        );
        let server = tokio::spawn(async move { axum::serve(listener, stub).await.unwrap() });
        let (app, calls) = gateway_at(url);
        let body = json!({
            "request_contract_version":"natal_reading_request_v3",
            "context":{"target_language_code":"fr","audience_level":"general"},
            "astrology_profile":"traditional","reference_version_id":1,
            "birth":{"date":"2000-01-01","precision":{"precision":"exact","time":"12:00:00","timezone":"UTC"},
                "location":{"latitude":48.8566,"longitude":2.3522},
                "systems":{"zodiacal_reference_system":"tropical","coordinate_reference_system":"geocentric","house_system":"placidus"}}
        });
        let response = app
            .oneshot(
                Request::post("/v2/natal/full/free")
                    .header("content-type", "application/json")
                    .header("idempotency-key", key())
                    .header("x-window-resume-secret", SECRET)
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), expected);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["error"]["code"], "CALCULATION_REJECTED");
        assert_eq!(body["error"]["details"]["field"], "location");
        assert_eq!(
            body["error"]["details"]["action"],
            "Check the selected input or retry when the service is available."
        );
        assert!(!body.to_string().contains(SECRET));
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        server.abort();
    }
}

#[tokio::test]
async fn valid_but_stale_calculation_cannot_be_used_for_another_school() {
    use super::gateway_natal_setup::Harness;
    let harness = Harness::new().await;
    let request = harness.request("traditional");
    let (status, response) = harness
        .post(
            "/v2/natal/full/free/inspect",
            &request,
            &key(),
            SECRET,
            false,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let stale = response["calculation"].clone();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let stub = Router::new().route(
        "/v1/internal/calculations/natal",
        post(move || {
            let stale = stale.clone();
            async move { Json(stale) }
        }),
    );
    let server = tokio::spawn(async move { axum::serve(listener, stub).await.unwrap() });
    let (app, calls) = gateway_at(url);
    let modern = harness.request("modern");
    let response = app
        .oneshot(
            Request::post("/v2/natal/full/free")
                .header("content-type", "application/json")
                .header("idempotency-key", key())
                .header("x-window-resume-secret", SECRET)
                .body(Body::from(modern.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    server.abort();
}
