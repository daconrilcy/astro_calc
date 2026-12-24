use std::sync::{Arc, Mutex};

use astral_llm_api::{auth::require_api_key, routes, state::AppState};
use astral_llm_application::{
    build_provider_map, GenerateReadingUseCase, IntegrationJobValidator, ModelCapabilityRegistry,
    PromptCompiler, ProviderCircuitBreaker, ProviderRouter, ResponseValidator, SchemaRegistry,
};
use astral_llm_domain::{
    EngineDefaults, FallbackPolicy, PrivacyPolicy, ProviderKind, ServiceLimits,
};
use astral_llm_infra::{
    integration_services_map, load_integration_services, AppConfig, CanonicalCatalog,
    JobPersistence, RunPersistence,
};
use astral_llm_providers::FakeProvider;
use axum::{body::Body, http::Request, middleware, Router};
use serde_json::Value;
use sqlx::{postgres::PgPoolOptions, PgPool};
use tower::ServiceExt;
use uuid::Uuid;

pub const API_KEY: &str = "p9-t3-shared-key";
pub const SECRET_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
pub const SECRET_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

pub struct Harness {
    pub pool: PgPool,
    pub app: Router,
    pub state: AppState,
    pub catalog: Arc<CanonicalCatalog>,
    owned: Mutex<Vec<Uuid>>,
}

impl Harness {
    pub async fn new() -> Self {
        let url = std::env::var("DATABASE_URL").expect("isolated DATABASE_URL required");
        let expected =
            std::env::var("ASTRAL_CALCULATION_TEST_DATABASE").expect("recipe database required");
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
        let parsed = reqwest::Url::parse(&url).unwrap();
        assert!(matches!(parsed.scheme(), "postgres" | "postgresql"));
        assert!(
            matches!(
                parsed.host_str(),
                Some("localhost" | "127.0.0.1" | "postgres")
            ) || parsed
                .host_str()
                .is_some_and(|host| host.starts_with("p9_") || host.starts_with("p10_"))
        );
        assert_eq!(parsed.path().trim_start_matches('/'), expected);
        let pool = PgPoolOptions::new()
            .max_connections(12)
            .connect(&url)
            .await
            .unwrap();
        let identity: (String, String) =
            sqlx::query_as("SELECT current_database(), current_schema()")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(identity, (expected, "public".into()));
        ensure_audit_prerequisites(&pool).await;
        let services = load_integration_services(&pool).await;
        let catalog = Arc::new(CanonicalCatalog {
            integration_services: integration_services_map(&services),
            ..Default::default()
        });
        assert_eq!(catalog.integration_services.len(), 16);
        let privacy = PrivacyPolicy::default();
        let router = ProviderRouter::new(
            build_provider_map(vec![Arc::new(FakeProvider)]),
            FallbackPolicy::disabled(),
            Arc::new(ModelCapabilityRegistry::bootstrap()),
            privacy.clone(),
            Arc::new(ProviderCircuitBreaker::new(5, 60)),
            None,
        );
        let schemas = Arc::new(SchemaRegistry::new());
        let use_case = Arc::new(GenerateReadingUseCase::new(
            router,
            PromptCompiler::new(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../prompts"),
            ),
            ResponseValidator::new(schemas.clone()),
            EngineDefaults {
                provider: ProviderKind::Fake,
                model: "fake-model".into(),
            },
            ServiceLimits::default(),
            catalog.clone(),
            privacy,
            false,
            None,
        ));
        let mut config = AppConfig::try_from_env().unwrap();
        config.api_key = Some(API_KEY.into());
        config.default_provider = ProviderKind::Fake;
        config.enable_fake_provider = true;
        let state = AppState {
            use_case,
            schema_registry: schemas,
            config,
            persistence: Some(Arc::new(RunPersistence::new(pool.clone()))),
            job_persistence: Some(Arc::new(JobPersistence::new(pool.clone()))),
            integration_job_validator: Some(Arc::new(IntegrationJobValidator::new())),
            concurrency_limit: None,
            api_key_limiter: None,
            interpretation_profile_count: catalog.interpretation_profiles.len(),
            calculator_client: None,
        };
        let app = routes::router(state.clone()).layer(middleware::from_fn_with_state(
            state.clone(),
            require_api_key,
        ));
        Self {
            pool,
            app,
            state,
            catalog,
            owned: Mutex::default(),
        }
    }

    pub fn example(&self, code: &str) -> Value {
        self.state
            .use_case
            .catalog()
            .integration_service(code)
            .unwrap()
            .example_request_json
            .clone()
            .unwrap()
    }

    pub async fn request(
        &self,
        method: &str,
        path: &str,
        tenant: &str,
        key: Option<&str>,
        secret: Option<&str>,
        idem: Option<&str>,
        body: Option<&Value>,
    ) -> (u16, Value) {
        let mut builder = Request::builder()
            .method(method)
            .uri(path)
            .header("X-Tenant-Id", tenant);
        if let Some(key) = key {
            builder = builder.header("X-Api-Key", key);
        }
        if let Some(secret) = secret {
            builder = builder.header("X-Window-Resume-Secret", secret);
        }
        if let Some(idem) = idem {
            builder = builder.header("Idempotency-Key", idem);
        }
        let body = match body {
            Some(body) => {
                builder = builder.header("content-type", "application/json");
                Body::from(body.to_string())
            }
            None => Body::empty(),
        };
        let response = self
            .app
            .clone()
            .oneshot(builder.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status().as_u16();
        let bytes = axum::body::to_bytes(response.into_body(), 4 * 1024 * 1024)
            .await
            .unwrap();
        let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, json)
    }

    pub async fn submit(
        &self,
        tenant: &str,
        secret: &str,
        idem: &str,
        body: &Value,
    ) -> (u16, Value) {
        let response = self
            .request(
                "POST",
                "/v1/jobs",
                tenant,
                Some(API_KEY),
                Some(secret),
                Some(idem),
                Some(body),
            )
            .await;
        if matches!(response.0, 200 | 202) {
            self.owned.lock().unwrap().push(id(&response.1));
        }
        response
    }

    pub async fn cancel_owned(&self) {
        let ids = self.owned.lock().unwrap().clone();
        sqlx::query("UPDATE llm_jobs SET status='cancelled', progress_json=NULL, completed_at=NOW() WHERE run_id=ANY($1) AND status='queued'")
            .bind(ids).execute(&self.pool).await.unwrap();
    }

    pub async fn terminal(&self, run: Uuid, success: bool) {
        let (status, result, error) = if success {
            (
                "completed",
                Some(serde_json::json!({
                    "calculation": {"private_result": "resultat-confidentiel"},
                    "reading_status": "unavailable",
                    "reading": null
                })),
                None,
            )
        } else {
            (
                "failed",
                None,
                Some(serde_json::json!({"private_error": "erreur-confidentielle"})),
            )
        };
        let rows = sqlx::query(
            "UPDATE llm_jobs SET status=$2, result_json=$3, error_json=$4, completed_at=NOW() WHERE run_id=$1"
        ).bind(run).bind(status).bind(result).bind(error).execute(&self.pool).await.unwrap();
        assert_eq!(rows.rows_affected(), 1);
    }
}

async fn ensure_audit_prerequisites(pool: &PgPool) {
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock(78190343)")
        .execute(&mut *tx)
        .await
        .unwrap();
    let exists: bool =
        sqlx::query_scalar("SELECT to_regclass('public.llm_generation_steps') IS NOT NULL")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    if !exists {
        sqlx::raw_sql(include_str!(
            "../../astral_llm/crates/astral_llm_infra/sql/llm_audit_extensions.sql"
        ))
        .execute(&mut *tx)
        .await
        .unwrap();
    }
    tx.commit().await.unwrap();
}

pub fn id(body: &Value) -> Uuid {
    Uuid::parse_str(body["run_id"].as_str().expect("run_id")).unwrap()
}

pub fn unique() -> String {
    Uuid::new_v4().to_string()
}
