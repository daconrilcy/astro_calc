use std::sync::{Arc, Mutex};

use astral_llm_api::{auth::require_api_key, routes, state::AppState};
use astral_llm_application::{
    GenerateReadingUseCase, IntegrationJobValidator, ModelCapabilityRegistry, PromptCompiler,
    ProviderCircuitBreaker, ProviderRouter, ResponseValidator, SchemaRegistry, build_provider_map,
};
use astral_llm_domain::{
    EngineDefaults, FallbackPolicy, PrivacyPolicy, ProviderKind, ServiceLimits,
};
use astral_llm_infra::{
    AppConfig, CanonicalCatalog, JobPersistence, RunPersistence, integration_services_map,
    load_integration_services,
};
use astral_llm_providers::FakeProvider;
use axum::{Router, body::Body, http::Request, middleware};
use serde_json::Value;
use sqlx::{PgPool, postgres::PgPoolOptions};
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
    queue: super::queue::Queue,
}

impl Harness {
    pub async fn new() -> Self {
        let url = std::env::var("DATABASE_URL").expect("isolated DATABASE_URL required");
        let expected =
            std::env::var("ASTRAL_CALCULATION_TEST_DATABASE").expect("recipe database required");
        let queue = super::queue::Queue::create(&url, &expected).await;
        let pool = PgPoolOptions::new()
            .max_connections(12)
            .connect_with(queue.options())
            .await
            .unwrap();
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
            queue,
        }
    }

    pub async fn observer(&self) -> sqlx::PgConnection {
        self.queue.observer().await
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

pub fn id(body: &Value) -> Uuid {
    Uuid::parse_str(body["run_id"].as_str().expect("run_id")).unwrap()
}

pub fn unique() -> String {
    Uuid::new_v4().to_string()
}
