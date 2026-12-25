use std::path::PathBuf;
use std::sync::Arc;

use astral_calculator::application::window_calculation::WindowPolicy;
use astral_calculator::astrology::ephemeris::SwissEphemerisEngine;
use astral_calculator::domain::RuntimeOptions;
use astral_calculator::runtime::build_runtime_service;
use astral_calculator_http::{
    app::build_app_with_policy, config::AppConfig, schema_registry::SchemaRegistry, state::AppState,
};
use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

pub(super) const NATAL: &str = "/v1/internal/calculations/natal";

pub(super) struct HttpSetup {
    pub version: i32,
    pub registry: Arc<SchemaRegistry>,
    pub pool: PgPool,
    app: Router,
    key: String,
}

impl HttpSetup {
    pub(super) async fn new() -> Self {
        let expected = std::env::var("ASTRAL_CALCULATION_TEST_DATABASE").unwrap();
        assert!(expected.starts_with('p') && expected.contains('_'));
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
        let key = uuid::Uuid::new_v4().to_string();
        let mut config = AppConfig::from_env();
        config.api_key = Some(key.clone());
        let registry = Arc::new(SchemaRegistry::from_dir(&config.schemas_dir).unwrap());
        let ephe = PathBuf::from(std::env::var_os("ASTRAL_EPHEMERIS_PATH").unwrap());
        let service = build_runtime_service(
            pool.clone(),
            SwissEphemerisEngine::new(ephe),
            RuntimeOptions::default(),
        );
        let app = build_app_with_policy(
            AppState {
                config,
                pool: pool.clone(),
                service: Arc::new(service),
                schema_registry: registry.clone(),
            },
            WindowPolicy {
                max_block_seconds: 2,
                ..WindowPolicy::default()
            },
        );
        Self {
            version,
            registry,
            pool,
            app,
            key,
        }
    }

    pub(super) fn natal(&self, school: &str) -> Value {
        json!({
            "request_contract_version": "astro_engine_request_v2", "calculation_type": "natal",
            "request": {
                "subject_label": null,
                "selection": {"astrology_profile": school, "reference_version_id": self.version, "interpretation_profile_code": "natal_basic"},
                "input": {
                    "date": "2000-01-01",
                    "precision": {"precision": "exact", "time": "12:00:00", "timezone": "UTC"},
                    "location": {"latitude_deg": 48.8566, "longitude_deg": 2.3522},
                    "systems": {"zodiacal_reference_system": "tropical", "coordinate_reference_system": "geocentric", "house_system": "placidus"}
                }
            },
            "projection_level": "expert", "language_code": "fr"
        })
    }

    pub(super) async fn post(&self, body: &Value) -> (StatusCode, Value) {
        let request = Request::post(NATAL)
            .header("content-type", "application/json")
            .header("x-api-key", &self.key)
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, serde_json::from_slice(&bytes).expect("HTTP JSON"))
    }
}

pub(super) fn assert_no_internal_data(body: &Value) {
    let text = body.to_string();
    for secret in ["postgresql://", "DATABASE_URL", "scope_hash", "secret_hash"] {
        assert!(!text.contains(secret), "{secret}");
    }
}
