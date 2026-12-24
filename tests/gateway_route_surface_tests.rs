use std::sync::Arc;

use astral_gateway::{
    clients::{HttpCalculatorClient, HttpLlmClient},
    router,
    routes::request_timeout_with_margin,
    state::AppState,
};
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use tower::ServiceExt;

#[tokio::test]
async fn horoscope_routes_exist_and_retired_routes_do_not() {
    let app = router(AppState {
        calculator: Arc::new(
            HttpCalculatorClient::new("http://127.0.0.1:1".into(), None, 1000).unwrap(),
        ),
        llm: Arc::new(HttpLlmClient::new("http://127.0.0.1:1".into(), None, 1000).unwrap()),
    });
    for path in [
        "/v2/horoscope/daily/free",
        "/v2/horoscope/daily/basic",
        "/v2/horoscope/daily/premium",
        "/v2/horoscope/period/free",
        "/v2/horoscope/period/basic",
        "/v2/horoscope/period/premium",
    ] {
        let response = app
            .clone()
            .oneshot(
                Request::post(path)
                    .header("content-type", "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(response.status(), StatusCode::NOT_FOUND, "{path}");
    }
    for path in ["/v1/readings/generate", "/v1/readings/natal/simplified"] {
        let response = app
            .clone()
            .oneshot(
                Request::post(path)
                    .header("content-type", "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
    }
}

#[test]
fn gateway_request_timeout_margin_adds_five_seconds() {
    assert_eq!(request_timeout_with_margin(900_000).as_millis(), 905_000);
    assert_eq!(request_timeout_with_margin(0).as_millis(), 6_000);
}
