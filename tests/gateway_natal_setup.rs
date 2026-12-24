use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Arc, Mutex,
};

use astral_gateway::{
    clients::HttpCalculatorClient, ports::LlmPort, router, state::AppState as GatewayState,
};
use async_trait::async_trait;
use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
    Router,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

const API_KEY: &str = "p9-calculator-recipe-key";
pub(super) const SECRET: &str = "0123456789abcdef0123456789abcdef";

#[derive(Default)]
pub(super) struct LlmProbe {
    calls: Arc<AtomicUsize>,
    preparations: AtomicUsize,
    fail_preparation: AtomicBool,
    last_request: Mutex<Option<Value>>,
    reading_override: Mutex<Option<Value>>,
}

struct CountingLlm(Arc<LlmProbe>);

#[async_trait]
impl LlmPort for CountingLlm {
    async fn generate_reading(
        &self,
        request: &Value,
    ) -> Result<Value, astral_gateway::error::GatewayError> {
        self.0.calls.fetch_add(1, Ordering::SeqCst);
        *self.0.last_request.lock().unwrap() = Some(request.clone());
        if let Some(response) = self.0.reading_override.lock().unwrap().clone() {
            return Ok(response);
        }
        Ok(json!({
            "status":"success", "run_id":"recipe-run",
            "reading": {
                "schema_version":"natal_reading_v1",
                "language":request.pointer("/product_context/user_language").unwrap_or(&Value::Null),
                "reading_type":request.pointer("/product_context/product_code").unwrap_or(&Value::Null),
                "summary":{"title":"Lecture","short_text":"Lecture de recette"},
                "chapters":[], "legal":{"disclaimer":"Recette"},
                "quality":{"used_provider":"fake","used_model":"fake","generation_mode":"single_pass","prompt_family":"test","prompt_version":"v1","astro_contract_version":"v2","fallback_used":false}
            }
        }))
    }

    async fn prepare_natal_explanations(
        &self,
        _request: &Value,
    ) -> Result<Value, astral_gateway::error::GatewayError> {
        self.0.preparations.fetch_add(1, Ordering::SeqCst);
        if self.0.fail_preparation.load(Ordering::SeqCst) {
            return Err(astral_gateway::error::GatewayError::upstream(
                "private upstream failure",
            ));
        }
        Ok(json!({
            "explanations":{"status":"complete","items":[{"fact_id":"recipe-fact","explanation":"Explication"}]},
            "neutral_explanations":{"_type":"neutral_natal_explanations","items":[{"fact_id":"recipe-fact","explanation":"Explication"}]}
        }))
    }
}

pub(super) struct Harness {
    app: Router,
    probe: Arc<LlmProbe>,
    version: i32,
    pool: PgPool,
    server: tokio::task::JoinHandle<()>,
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.server.abort();
    }
}

impl Harness {
    pub(super) async fn new() -> Self {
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
        let pool = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
            .await
            .unwrap();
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
        let (url, server) = calculation_support::start_calculator(pool.clone(), API_KEY, 2).await;
        let (app, probe) = gateway_with_probe(url);
        Self {
            app,
            probe,
            version,
            pool,
            server,
        }
    }

    pub(super) fn request(&self, school: &str) -> Value {
        json!({
            "request_contract_version":"natal_reading_request_v3",
            "context":{"request_id":"p9-recipe","target_language_code":"fr","audience_level":"general"},
            "astrology_profile":school, "reference_version_id":self.version,
            "birth":{"date":"2000-01-01",
                "precision":{"precision":"exact","time":"12:00:00","timezone":"UTC"},
                "location":{"latitude":48.8566,"longitude":2.3522,"label":"Paris"},
                "systems":{"zodiacal_reference_system":"tropical","coordinate_reference_system":"geocentric","house_system":"placidus"}
            }
        })
    }

    pub(super) async fn post(
        &self,
        path: &str,
        body: &Value,
        key: &str,
        secret: &str,
        resume: bool,
    ) -> (StatusCode, Value) {
        let mut req = Request::post(path)
            .header("content-type", "application/json")
            .header("idempotency-key", key)
            .header("x-window-resume-secret", secret);
        if resume {
            req = req.header("x-window-resume", "true");
        }
        let response = self
            .app
            .clone()
            .oneshot(req.body(Body::from(body.to_string())).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        assert!(!value.to_string().contains(secret));
        assert!(!value.to_string().contains(API_KEY));
        (status, value)
    }

    pub(super) async fn remove_window(&self, key: &str) {
        calculation_support::remove_window(&self.pool, key).await;
    }

    pub(super) fn preparations(&self) -> usize {
        self.probe.preparations.load(Ordering::SeqCst)
    }

    pub(super) fn last_request(&self) -> Option<Value> {
        self.probe.last_request.lock().unwrap().clone()
    }

    pub(super) fn fail_preparation(&self) {
        self.probe.fail_preparation.store(true, Ordering::SeqCst);
    }

    pub(super) fn override_reading(&self, response: Value) {
        *self.probe.reading_override.lock().unwrap() = Some(response);
    }

    pub(super) fn calls(&self) -> usize {
        self.probe.calls.load(Ordering::SeqCst)
    }
}

pub(super) fn gateway_at(url: String) -> (Router, Arc<AtomicUsize>) {
    let probe = Arc::new(LlmProbe::default());
    let calls = probe.calls.clone();
    let app = gateway_with_probe_app(url, probe);
    (app, calls)
}

fn gateway_with_probe(url: String) -> (Router, Arc<LlmProbe>) {
    let probe = Arc::new(LlmProbe::default());
    let app = gateway_with_probe_app(url, probe.clone());
    (app, probe)
}

fn gateway_with_probe_app(url: String, probe: Arc<LlmProbe>) -> Router {
    router(GatewayState {
        calculator: Arc::new(HttpCalculatorClient::new(url, Some(API_KEY.into()), 30_000).unwrap()),
        llm: Arc::new(CountingLlm(probe)),
    })
}

pub(super) fn key() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

fn schemas() -> &'static std::collections::HashMap<String, jsonschema::JSONSchema> {
    static SCHEMAS: std::sync::OnceLock<std::collections::HashMap<String, jsonschema::JSONSchema>> =
        std::sync::OnceLock::new();
    SCHEMAS.get_or_init(|| {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../contracts");
        let mut options = jsonschema::JSONSchema::options();
        let mut targets = std::collections::HashMap::new();
        for dir in ["common", "public", "calculator"] {
            for entry in std::fs::read_dir(root.join(dir)).unwrap() {
                let path = entry.unwrap().path();
                if path.extension().and_then(|s| s.to_str()) != Some("json") {
                    continue;
                }
                let document: Value =
                    serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
                if let Some(id) = document.get("$id").and_then(Value::as_str) {
                    options.with_document(id.to_owned(), document.clone());
                }
                if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                    if [
                        "natal_reading_request_v3.schema.json",
                        "natal_reading_response_v3.schema.json",
                        "natal_calculation_progress_v1.schema.json",
                    ]
                    .contains(&name)
                    {
                        targets.insert(name.to_owned(), document);
                    }
                }
            }
        }
        targets
            .into_iter()
            .map(|(name, document)| {
                let schema = options.compile(&document).unwrap();
                (name, schema)
            })
            .collect()
    })
}

pub(super) fn validate_schema(name: &str, value: &Value) {
    if let Err(errors) = schemas()[name].validate(value) {
        panic!(
            "schema {name}: {}",
            errors.map(|e| e.to_string()).collect::<Vec<_>>().join("; ")
        );
    };
}
