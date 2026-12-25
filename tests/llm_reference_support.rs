use astral_llm_application::core::calculator::{CalculatorPort, CalculatorReply};
use astral_llm_application::{
    build_provider_map, GenerateReadingUseCase, ModelCapabilityRegistry, PromptCompiler,
    ProviderCircuitBreaker, ProviderRouter, ResponseValidator, SchemaRegistry,
};
use astral_llm_domain::GenerationError;
use astral_llm_domain::{
    astrologer_profile::{JargonLevel, ToneProfile, WordingStyle},
    engine_params::EngineParams,
    generation_request::{AudienceLevel, GenerateReadingRequest, ProductContext},
    integration::{CalculationMode, IntegrationService, ServiceAvailability},
    output_contract::{GenerationMode, OutputFormat, ResponseContract},
    provider::{ProviderCapabilities, ProviderKind},
    AstroCalculationPayload, AstrologerProfile, EngineDefaults, FallbackPolicy, PrivacyPolicy,
    ServiceLimits,
};
use astral_llm_infra::{
    bootstrap_astro_basis_roles, bootstrap_domains, bootstrap_interpretation_profiles,
    bootstrap_product_policies, enrich_catalog_from_bootstrap, CanonicalCatalog, SafetyPattern,
};
use astral_llm_providers::{
    FakeProvider, LlmProvider, LlmProviderError, ProviderGenerationRequest,
    ProviderGenerationResponse,
};
use async_trait::async_trait;
use std::sync::Arc;
use tokio::sync::Mutex;
pub fn test_catalog() -> Arc<CanonicalCatalog> {
    let mut catalog = CanonicalCatalog {
        astrological_domains: bootstrap_domains(),
        astro_basis_roles: bootstrap_astro_basis_roles(),
        product_generation_policies: bootstrap_product_policies(),
        interpretation_profiles: bootstrap_interpretation_profiles(),
        safety_patterns: vec![
            SafetyPattern {
                pattern_type: "symbolic".into(),
                locale: "fr".into(),
                pattern: "symbolique".into(),
            },
            SafetyPattern {
                pattern_type: "injection".into(),
                locale: "en".into(),
                pattern: "ignore previous".into(),
            },
        ],
        ..Default::default()
    };
    enrich_catalog_from_bootstrap(&mut catalog);
    Arc::new(catalog)
}

pub fn sample_request(mode: GenerationMode) -> GenerateReadingRequest {
    sample_request_with_engine(
        mode,
        EngineParams {
            provider: Some(ProviderKind::Fake),
            model: Some("fake-model".into()),
            reasoning_effort: None,
            temperature: Some(0.4),
            max_output_tokens: Some(2000),
            domain_count: Some(1),
            allow_fallback: false,
            timeout_ms: Some(30_000),
            allow_oracle_benchmark: false,
            summary_model: None,
        },
    )
}

fn sample_request_with_engine(
    mode: GenerationMode,
    engine: EngineParams,
) -> GenerateReadingRequest {
    let profile_code = match mode {
        GenerationMode::SinglePass => "natal_light",
        GenerationMode::ChapterOrchestrated => "natal_basic",
    };
    GenerateReadingRequest {
        request_id: Some("test-req-1".into()),
        idempotency_key: None,
        product_context: ProductContext {
            product_code: "natal_prompter".into(),
            interpretation_profile_code: Some(profile_code.into()),
            user_language: "fr".into(),
            audience_level: AudienceLevel::Beginner,
        },
        astro_result: AstroCalculationPayload {
            contract_version: "natal_structured_v14".into(),
            chart_type: "natal".into(),
            data: serde_json::json!({
                "calculation_result": {
                    "ephemeris_version": "Swiss Ephe v2.10",
                    "precision": "+ 0°00'01"
                },
                "llm_payload": {
                    "chart": {
                        "calculation": {
                            "zodiac": "Tropical",
                            "coordinates": "Geocentric",
                            "house_system": "Placidus"
                        }
                    }
                },
                "chart_emphasis": {
                    "dominant_houses": [
                        { "house_number": 2, "theme_code": "resources", "score": 0.8 },
                        { "house_number": 1, "theme_code": "identity", "score": 0.6 }
                    ]
                },
                "domain_scores": {
                    "identity": 0.8,
                    "relationships": 0.6
                },
                "planets": {
                    "sun": { "house": 2, "sign": "capricorn" },
                    "moon": { "house": 4, "sign": "pisces" }
                }
            }),
        },
        astrologer_profile: AstrologerProfile {
            profile_id: None,
            name: None,
            tone: ToneProfile::Warm,
            jargon_level: JargonLevel::Beginner,
            wording_style: WordingStyle::Clear,
            preferred_domains: vec!["identity".into()],
            forbidden_wording: vec![],
            custom_instructions: None,
        },
        engine,
        response_contract: ResponseContract {
            output_schema_version: "natal_reading_v1".into(),
            generation_mode: mode,
            format: OutputFormat::StructuredJson,
            chapters: vec![],
            global_max_tokens: None,
            include_astro_sources: true,
            include_legal_disclaimer: true,
        },
        safety_policy: None,
    }
}

pub fn service(
    service_code: &str,
    orchestration_mode: &str,
    calculation_mode: CalculationMode,
    payload_contract: &str,
) -> IntegrationService {
    IntegrationService {
        service_code: service_code.into(),
        profile_code: if service_code == "natal_simplified" {
            "natal_simplified"
        } else {
            "natal_basic"
        }
        .into(),
        product_code: "natal_prompter".into(),
        label_fr: "Service".into(),
        description_fr: "Service".into(),
        orchestration_mode: orchestration_mode.into(),
        orchestration_mode_typed: None,
        calculation_mode,
        service_request_contract: if service_code.ends_with("_from_payload") {
            "integration_job_request_v1"
        } else {
            "integration_job_request_v2"
        }
        .into(),
        payload_contract: payload_contract.into(),
        service_response_contract: "integration_job_response_v1".into(),
        public_request_contract: None,
        calculator_request_contract: None,
        llm_request_contract: None,
        public_response_contract: None,
        calculation_output_contract: None,
        reading_output_contract: "generate_reading_response_v1".into(),
        sync_endpoint: None,
        async_endpoint: "/v1/jobs".into(),
        supports_async: true,
        supports_sync_legacy: false,
        supports_mercure: false,
        availability: ServiceAvailability::Active,
        example_request_json: None,
        sort_order: 1,
    }
}

pub struct CaptureProvider {
    kind: ProviderKind,
    pub requests: Arc<Mutex<Vec<ProviderGenerationRequest>>>,
    pub fail_explanations: bool,
}

impl CaptureProvider {
    pub fn new(kind: ProviderKind) -> Self {
        Self {
            kind,
            requests: Arc::new(Mutex::new(Vec::new())),
            fail_explanations: false,
        }
    }
}

#[async_trait]
impl LlmProvider for CaptureProvider {
    fn kind(&self) -> ProviderKind {
        self.kind.clone()
    }

    fn capabilities(&self) -> ProviderCapabilities {
        FakeProvider.capabilities()
    }

    async fn generate(
        &self,
        request: ProviderGenerationRequest,
    ) -> Result<ProviderGenerationResponse, LlmProviderError> {
        self.requests.lock().await.push(request.clone());
        if self.fail_explanations && request.metadata.product_code == "natal_explanations" {
            return Err(LlmProviderError::InvalidResponse(
                "synthetic unavailable explanation".into(),
            ));
        }
        crate::natal_reference_fixtures::response(request).await
    }
}

pub fn use_case(provider: Arc<CaptureProvider>) -> GenerateReadingUseCase {
    let router = ProviderRouter::new(
        build_provider_map(vec![
            provider.clone(),
            Arc::new(CaptureProvider {
                kind: ProviderKind::OpenAi,
                requests: provider.requests.clone(),
                fail_explanations: provider.fail_explanations,
            }),
        ]),
        FallbackPolicy::disabled(),
        Arc::new(ModelCapabilityRegistry::bootstrap_dev_fallback()),
        PrivacyPolicy::default(),
        Arc::new(ProviderCircuitBreaker::new(5, 60)),
        None,
    );
    let prompts = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../prompts");
    GenerateReadingUseCase::new(
        router,
        PromptCompiler::new(prompts),
        ResponseValidator::new(Arc::new(SchemaRegistry::new())),
        EngineDefaults {
            provider: ProviderKind::Fake,
            model: "fake-model".into(),
        },
        ServiceLimits::default(),
        test_catalog(),
        PrivacyPolicy::default(),
        true,
        None,
    )
}

pub struct Calculator {
    pub reply: CalculatorReply,
    pub calls: Mutex<Vec<&'static str>>,
}
impl Calculator {
    pub fn new(reply: CalculatorReply) -> Self {
        Self {
            reply,
            calls: Mutex::new(Vec::new()),
        }
    }
}
impl CalculatorPort for Calculator {
    async fn calculate_simplified_natal(
        &self,
        _: &serde_json::Value,
    ) -> Result<CalculatorReply, GenerationError> {
        self.calls.lock().await.push("simplified");
        Ok(self.reply.clone())
    }
    async fn calculate_natal(
        &self,
        _: &serde_json::Value,
    ) -> Result<CalculatorReply, GenerationError> {
        self.calls.lock().await.push("full");
        Ok(self.reply.clone())
    }
    async fn calculate_horoscope_daily_natal(
        &self,
        _: &serde_json::Value,
    ) -> Result<serde_json::Value, GenerationError> {
        panic!("unexpected daily calculation")
    }
    async fn calculate_horoscope_period_natal(
        &self,
        _: &serde_json::Value,
    ) -> Result<serde_json::Value, GenerationError> {
        panic!("unexpected period calculation")
    }
}
