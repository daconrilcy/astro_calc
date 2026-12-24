use std::sync::Arc;

use astral_calculator::application::window_calculation::{hash_window_credential, WindowPolicy};
use astral_calculator::astrology::ephemeris::SwissEphemerisEngine;
use astral_calculator::domain::RuntimeOptions;
use astral_calculator::runtime::build_runtime_service;
use astral_calculator_http::{
    app::build_candidate_app_with_policy, config::AppConfig, schema_registry::SchemaRegistry,
    state::AppState,
};
use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

use super::calculation_facts_setup::Setup;

pub(super) const NATAL: &str = "/v1/internal/calculations/natal";
pub(super) const SIMPLIFIED: &str = "/v1/internal/calculations/natal/simplified";
pub(super) const FACTS: &str = "/v1/internal/calculations/natal/facts";
pub(super) const DAILY: &str = "/v1/internal/calculations/horoscope/daily-natal";
pub(super) const PERIOD: &str = "/v1/internal/calculations/horoscope/period/natal";
pub(super) const SECRET: &str = "0123456789abcdef0123456789abcdef";

pub(super) struct HttpSetup {
    pub pool: PgPool,
    pub version: i32,
    pub app: Router,
    pub key: String,
    pub registry: Arc<SchemaRegistry>,
    ephe: std::path::PathBuf,
}

impl HttpSetup {
    pub async fn new() -> Self {
        let setup = Setup::new().await;
        let key = uuid::Uuid::new_v4().to_string();
        let config = AppConfig::from_env();
        let registry = Arc::new(SchemaRegistry::candidate_from_dir(&config.schemas_dir).unwrap());
        let mut result = Self {
            pool: setup.pool,
            version: setup.version,
            app: Router::new(),
            key,
            registry,
            ephe: setup.ephe,
        };
        result.app = result.router(&result.key);
        result
    }

    pub fn scope(&self) -> String {
        hash_window_credential("technical-client", &self.key)
    }

    pub fn router(&self, key: &str) -> Router {
        self.router_with_block(key, 2)
    }

    pub fn router_with_block(&self, key: &str, max_block_seconds: u64) -> Router {
        self.router_with_policy(
            key,
            WindowPolicy {
                max_block_seconds,
                ..WindowPolicy::default()
            },
        )
    }

    pub fn router_with_policy(&self, key: &str, policy: WindowPolicy) -> Router {
        let mut config = AppConfig::from_env();
        config.api_key = Some(key.into());
        let service = build_runtime_service(
            self.pool.clone(),
            SwissEphemerisEngine::new(&self.ephe),
            RuntimeOptions::default(),
        );
        build_candidate_app_with_policy(
            AppState {
                config,
                pool: self.pool.clone(),
                service: Arc::new(service),
                schema_registry: self.registry.clone(),
            },
            policy,
        )
    }

    pub fn natal(&self, school: &str, simplified: bool) -> Value {
        let profile = if simplified {
            "natal_simplified"
        } else {
            "natal_basic"
        };
        let version = if simplified {
            "astro_simplified_natal_request_v2"
        } else {
            "astro_engine_request_v2"
        };
        json!({
            "request_contract_version": version, "calculation_type": "natal",
            "request": {
                "subject_label": null,
                "selection": {"astrology_profile": school, "reference_version_id": self.version, "interpretation_profile_code": profile},
                "input": {
                    "date": "2000-01-01",
                    "precision": {"precision": "exact", "time": "12:00:00", "timezone": "UTC"},
                    "location": {"latitude_deg": 48.8566, "longitude_deg": 2.3522},
                    "systems": {"zodiacal_reference_system": "tropical", "coordinate_reference_system": "geocentric", "house_system": "placidus"}
                }
            },
            "projection_level": "compact", "language_code": "fr"
        })
    }

    pub async fn post(&self, path: &str, body: &Value) -> (StatusCode, Value) {
        post(&self.app, path, body, Some(&self.key), None).await
    }
}

pub(super) async fn post(
    app: &Router,
    path: &str,
    body: &Value,
    key: Option<&str>,
    window: Option<(&str, &str, bool)>,
) -> (StatusCode, Value) {
    let mut request = Request::post(path).header("content-type", "application/json");
    if let Some(key) = key {
        request = request.header("x-api-key", key);
    }
    if let Some((id, secret, resume)) = window {
        request = request
            .header("idempotency-key", id)
            .header("x-window-resume-secret", secret);
        if resume {
            request = request.header("x-window-resume", "true");
        }
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::from(body.to_string())).unwrap())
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

pub(super) fn alias(path: &str) -> String {
    path.replace("/v1/internal/calculations", "/v1/calculations")
}

pub(super) fn assert_ok(status: StatusCode, body: &Value) {
    assert_eq!(status, StatusCode::OK, "{body}");
}

pub(super) fn assert_no_internal_data(body: &Value) {
    let text = body.to_string();
    for secret in ["postgresql://", "DATABASE_URL", "scope_hash", "secret_hash"] {
        assert!(!text.contains(secret), "{secret}");
    }
}
