use std::sync::Arc;
use std::time::Duration;

use astral_llm_application::{
    build_capability_registry_with_db,
    prompt_trace::{configure_prompt_trace, PromptTraceSettings},
    provider_factory::{
        build_fallback_policy, build_providers, ProviderBootstrapConfig, ProviderBootstrapSecrets,
    },
    raw_provider_trace::{configure_raw_provider_trace, RawProviderTraceSettings},
    shared_reading_persistence, GenerateReadingUseCase, PromptCompiler, ProviderCircuitBreaker,
    ProviderRouter, ResponseValidator, SchemaRegistry,
};

use astral_llm_infra::{
    bootstrap_domains, bootstrap_product_policies, bootstrap_safety_patterns,
    calculator_api_key_from_env, calculator_base_url_from_env, enrich_catalog_from_bootstrap,
    init_tracing, load_active_provider_codes, load_canonical_catalog, load_model_capabilities,
    prompt_trace_dir_from_env, prompt_trace_enabled_from_env, raw_provider_trace_dir_from_env,
    raw_provider_trace_enabled_from_env, AppConfig, CalculatorClient, CanonicalCatalog,
    ConfigValidator, JobPersistence, MercurePublisher, ProviderSecrets, RunPersistence,
    SharedCanonicalCatalog,
};
use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;

#[tokio::main]
async fn main() {
    Box::pin(run_worker()).await;
}

async fn run_worker() {
    let (config, secrets) = bootstrap_config();

    let database_url = config
        .database_url
        .as_ref()
        .expect("DATABASE_URL required for astral_llm_worker");
    let pool = PgPoolOptions::new()
        .max_connections(3)
        .connect(database_url)
        .await
        .expect("database connection");

    let run_persistence = Arc::new(RunPersistence::new(pool.clone()));
    if config.db_auto_migrate {
        run_persistence.ensure_schema().await.expect("schema");
    } else {
        run_persistence
            .verify_schema()
            .await
            .expect("schema verify");
    }
    let jobs = Arc::new(JobPersistence::new(pool.clone()));

    let use_case = build_use_case(&config, &secrets, &pool, run_persistence).await;

    let calculator = CalculatorClient::new(
        calculator_base_url_from_env(),
        calculator_api_key_from_env(),
        config.limits.default_request_timeout_ms,
    )
    .expect("calculator client");

    let poll_ms = worker_poll_ms();
    let stale_secs = worker_stale_secs();
    let worker_id = format!("worker-{}", Uuid::new_v4());
    tracing::info!(worker_id = %worker_id, poll_ms, stale_secs, "astral_llm_worker started");
    let worker = astral_llm_worker::Worker::new(
        jobs,
        Arc::new(use_case),
        calculator,
        MercurePublisher::from_env(),
        worker_id,
        stale_secs,
    );
    run_loop(worker, poll_ms).await;
}

fn worker_poll_ms() -> u64 {
    std::env::var("ASTRAL_LLM_WORKER_POLL_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1_000)
}

fn worker_stale_secs() -> i64 {
    std::env::var("ASTRAL_LLM_WORKER_STALE_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(900)
}

async fn build_use_case(
    config: &AppConfig,
    secrets: &ProviderSecrets,
    pool: &sqlx::PgPool,
    run_persistence: Arc<RunPersistence>,
) -> GenerateReadingUseCase {
    let mut bootstrap_catalog = CanonicalCatalog {
        astrological_domains: bootstrap_domains(),
        safety_patterns: bootstrap_safety_patterns(),
        product_generation_policies: bootstrap_product_policies(),
        ..Default::default()
    };
    enrich_catalog_from_bootstrap(&mut bootstrap_catalog);
    let loaded = load_canonical_catalog(pool).await;
    let mut enriched = loaded;
    enrich_catalog_from_bootstrap(&mut enriched);
    let catalog: SharedCanonicalCatalog = Arc::new(enriched);

    let active_providers = load_active_provider_codes(pool).await;
    let db_models = load_model_capabilities(pool).await;
    let capability_registry = if db_models.is_empty() {
        astral_llm_application::build_capability_registry()
    } else {
        build_capability_registry_with_db(active_providers, db_models)
    };

    let provider_bootstrap = ProviderBootstrapConfig {
        default_provider: config.default_provider.clone(),
        fallback_policy: config.fallback_policy.clone(),
        enable_fake_provider: config.enable_fake_provider,
        default_request_timeout_ms: config.limits.default_request_timeout_ms,
        openai_base_url: config.openai_base_url.clone(),
        anthropic_base_url: config.anthropic_base_url.clone(),
        mistral_base_url: config.mistral_base_url.clone(),
    };
    let provider_secrets = ProviderBootstrapSecrets {
        openai_api_key: secrets.openai_api_key.clone(),
        anthropic_api_key: secrets.anthropic_api_key.clone(),
        mistral_api_key: secrets.mistral_api_key.clone(),
    };

    let provider_map = build_providers(&provider_bootstrap, &provider_secrets)
        .expect("LLM provider bootstrap failed");
    let router = ProviderRouter::new(
        provider_map,
        build_fallback_policy(&provider_bootstrap),
        capability_registry,
        config.privacy_policy.clone(),
        Arc::new(ProviderCircuitBreaker::new(
            config.circuit_breaker_failure_threshold,
            config.circuit_breaker_open_secs,
        )),
        Some(shared_reading_persistence(run_persistence.clone())),
    );
    let schema_registry = Arc::new(SchemaRegistry::new());
    GenerateReadingUseCase::new(
        router,
        PromptCompiler::new(&config.prompts_dir),
        ResponseValidator::new(schema_registry),
        config.engine_defaults(),
        config.limits.clone(),
        catalog,
        config.privacy_policy.clone(),
        config.legacy_product_code_shim_available(),
        Some(shared_reading_persistence(run_persistence.clone())),
    )
}

fn bootstrap_config() -> (AppConfig, ProviderSecrets) {
    init_tracing();
    astral_llm_infra::load_dotenv();
    let config = AppConfig::try_from_env().unwrap_or_else(|err| {
        panic!("invalid astral_llm_worker configuration: {err}");
    });
    let secrets = ProviderSecrets::from_env();
    if let Err(err) = ConfigValidator::validate(&config, &secrets) {
        panic!("invalid astral_llm_worker configuration: {err}");
    }
    configure_prompt_trace(PromptTraceSettings::from_runtime(
        prompt_trace_enabled_from_env(),
        prompt_trace_dir_from_env().map(Into::into),
    ));
    configure_raw_provider_trace(RawProviderTraceSettings::from_runtime(
        config.runtime_env,
        raw_provider_trace_enabled_from_env(config.runtime_env),
        raw_provider_trace_dir_from_env().map(Into::into),
    ));

    (config, secrets)
}

async fn run_loop(worker: astral_llm_worker::Worker, poll_ms: u64) {
    loop {
        match Box::pin(worker.tick()).await {
            Ok(true) => continue,
            Ok(false) => {}
            Err(_) => tracing::warn!("worker tick failed"),
        }
        tokio::time::sleep(Duration::from_millis(poll_ms)).await;
    }
}
