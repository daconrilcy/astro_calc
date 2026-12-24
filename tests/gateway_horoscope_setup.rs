use std::sync::Arc;

use astral_gateway::{
    clients::{HttpCalculatorClient, HttpLlmClient},
    router,
    state::AppState,
};
use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
    Router,
};
use calculation_support::HoroscopeLlmProbe;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

const API_KEY: &str = "p9-horoscope-recipe-key";
const SECRET: &str = "0123456789abcdef0123456789abcdef";

pub(super) struct Harness {
    app: Router,

    probe: Arc<HoroscopeLlmProbe>,
    calculator: tokio::task::JoinHandle<()>,
    llm: tokio::task::JoinHandle<()>,
    version: i32,
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.calculator.abort();
        self.llm.abort();
    }
}

impl Harness {
    pub(super) async fn new() -> Self {
        let pool = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
            .await
            .unwrap();
        let expected = std::env::var("ASTRAL_CALCULATION_TEST_DATABASE").unwrap();
        let (prefix, suffix) = expected.split_once('_').expect("recipe database name");
        assert!(
            prefix.starts_with('p')
                && prefix.len() > 1
                && prefix[1..].bytes().all(|c| c.is_ascii_digit())
        );
        assert!(
            !suffix.is_empty()
                && suffix
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_')
        );
        let identity: (String, String) =
            sqlx::query_as("SELECT current_database(), current_schema()")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(identity, (expected, "public".into()));
        let version = sqlx::query_scalar(
            "SELECT id FROM astral_reference_versions WHERE version='calculation_2026_v1'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let (calc_url, calculator) =
            calculation_support::start_calculator(pool.clone(), API_KEY, 2).await;
        let (llm_url, llm, probe) = calculation_support::start_horoscope_llm().await;
        let app = router(AppState {
            calculator: Arc::new(
                HttpCalculatorClient::new(calc_url, Some(API_KEY.into()), 120_000).unwrap(),
            ),
            llm: Arc::new(HttpLlmClient::new(llm_url, None, 120_000).unwrap()),
        });
        Self {
            app,

            probe,
            calculator,
            llm,
            version,
        }
    }

    pub(super) async fn chart(&self, school: &str) -> String {
        let body = json!({
            "request_contract_version":"natal_reading_request_v3",
            "context":{"request_id":"p9-horoscope","target_language_code":"fr","audience_level":"intermediate"},
            "astrology_profile":school, "reference_version_id":self.version,
            "birth":{"date":"2000-01-01",
                "precision":{"precision":"exact","time":"12:00:00","timezone":"UTC"},
                "location":{"latitude":48.8566,"longitude":2.3522,"label":"Paris"},
                "systems":{"zodiacal_reference_system":"tropical","coordinate_reference_system":"geocentric","house_system":"placidus"}
            }
        });
        let (status, response) = self.post("/v2/natal/full/basic/inspect", &body).await;
        assert_eq!(status, StatusCode::OK, "{:?}", response.get("error"));
        response["calculation"]["calculation_result"]["chart_calculation_id"]
            .as_i64()
            .unwrap_or_else(|| panic!("chart id missing"))
            .to_string()
    }

    pub(super) fn request(&self, school: &str, chart: &str, variant: &str, tier: &str) -> Value {
        let version = match (variant, tier) {
            ("daily", "free") => "horoscope_daily_natal_request_v3",
            ("daily", "basic") => "horoscope_basic_daily_natal_request_v3",
            ("daily", "premium") => "horoscope_premium_daily_local_request_v3",
            _ => "horoscope_period_natal_request_v3",
        };
        let mut body = json!({
            "request_contract_version":version, "astrology_profile":school,
            "reference_version_id":self.version, "timezone":"UTC",
            "target_language":"fr", "chart_calculation_id":chart, "audience_level":"general"
        });
        if variant == "daily" {
            body["date"] = json!("2026-06-07");
        } else {
            body["timezone"] = json!("Europe/Paris");
            body["anchor_date"] = json!("2026-06-07");
        }
        if variant == "daily" && tier == "premium" {
            body["house_system"] = json!("placidus");
            body["location"] = json!({"latitude":48.8566,"longitude":2.3522,"label":"Paris"});
        }
        body
    }

    pub(super) async fn post(&self, path: &str, body: &Value) -> (StatusCode, Value) {
        self.post_with_secret(path, body, SECRET).await
    }

    pub(super) async fn post_with_secret(
        &self,
        path: &str,
        body: &Value,
        secret: &str,
    ) -> (StatusCode, Value) {
        let key = uuid::Uuid::new_v4().simple().to_string();
        let request = Request::post(path)
            .header("content-type", "application/json")
            .header("idempotency-key", &key)
            .header("x-window-resume-secret", secret)
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let value: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        let text = value.to_string();
        assert!(
            !text.contains(SECRET)
                && !text.contains(secret)
                && !text.contains(API_KEY)
                && !text.contains(&key)
        );
        (status, value)
    }

    pub(super) fn renders(&self) -> usize {
        self.probe.renders()
    }
    pub(super) fn leaks(&self) -> usize {
        self.probe.leaks()
    }
}
