use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

use astral_llm_application::{
    build_capability_registry, GenerateReadingUseCase, PromptCompiler, ProviderCircuitBreaker,
    ProviderRouter, ResponseValidator, SchemaRegistry,
};
use astral_llm_domain::{
    EngineDefaults, FallbackPolicy, PrivacyPolicy, ProviderKind, ServiceLimits,
};
use astral_llm_infra::{AppConfig, CanonicalCatalog};
use axum::{
    body::{to_bytes, Body},
    extract::State,
    http::Request,
    middleware,
    middleware::Next,
    response::Response,
};
use tokio::task::JoinHandle;

#[derive(Default)]
pub struct HoroscopeLlmProbe {
    renders: AtomicUsize,
    leaks: AtomicUsize,
}

impl HoroscopeLlmProbe {
    pub fn renders(&self) -> usize {
        self.renders.load(Ordering::SeqCst)
    }
    pub fn leaks(&self) -> usize {
        self.leaks.load(Ordering::SeqCst)
    }
}

async fn inspect_requests(
    State(probe): State<Arc<HoroscopeLlmProbe>>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let render = request.uri().path().ends_with("/render-gateway");
    if render {
        probe.renders.fetch_add(1, Ordering::SeqCst);
    }
    let headers_leak = request.headers().contains_key("idempotency-key")
        || request.headers().contains_key("x-window-resume-secret")
        || request.headers().contains_key("x-window-resume");
    let (parts, body) = request.into_parts();
    let bytes = to_bytes(body, 4 * 1024 * 1024).await.unwrap();
    let body_leak = String::from_utf8_lossy(&bytes).contains("0123456789abcdef0123456789abcdef");
    if headers_leak || body_leak {
        probe.leaks.fetch_add(1, Ordering::SeqCst);
    }
    next.run(Request::from_parts(parts, Body::from(bytes)))
        .await
}

pub async fn start_horoscope_llm() -> (String, JoinHandle<()>, Arc<HoroscopeLlmProbe>) {
    let config = AppConfig::from_env().unwrap();
    let privacy = PrivacyPolicy::default();
    let router = ProviderRouter::new(
        Default::default(),
        FallbackPolicy::disabled(),
        build_capability_registry(),
        privacy.clone(),
        Arc::new(ProviderCircuitBreaker::new(5, 60)),
        None,
    );
    let schemas = Arc::new(SchemaRegistry::new());
    let prompts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../astral_llm/prompts");
    let use_case = GenerateReadingUseCase::new(
        router,
        PromptCompiler::new(prompts),
        ResponseValidator::new(schemas.clone()),
        EngineDefaults {
            provider: ProviderKind::Fake,
            model: "fake-model".into(),
        },
        ServiceLimits::default(),
        Arc::new(CanonicalCatalog::default()),
        privacy,
        false,
        None,
    );
    let state = astral_llm_api::state::AppState {
        use_case: Arc::new(use_case),
        schema_registry: schemas,
        config,
        persistence: None,
        job_persistence: None,
        integration_job_validator: None,
        concurrency_limit: None,
        api_key_limiter: None,
        interpretation_profile_count: 0,
        calculator_client: None,
    };
    let probe = Arc::new(HoroscopeLlmProbe::default());
    let app = astral_llm_api::routes::router(state).layer(middleware::from_fn_with_state(
        probe.clone(),
        inspect_requests,
    ));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (url, server, probe)
}
