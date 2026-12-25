use crate::reference_transport::LocalMistral;
use astral_llm_application::{
    build_provider_map, GenerateReadingUseCase, ModelCapabilityRegistry, PromptCompiler,
    ProviderCircuitBreaker, ProviderRouter, ResponseValidator, SchemaRegistry,
};
use astral_llm_domain::{provider::ProviderKind, SafetyMode};
use astral_llm_domain::{EngineDefaults, FallbackPolicy, PrivacyPolicy, ServiceLimits};
use astral_llm_providers::{PromptRole, ProviderGenerationRequest};
use serde_json::{json, Value};
use std::sync::Arc;

pub fn check_schema(request: &ProviderGenerationRequest, vendor: &str) {
    let step = request.metadata.prompt_trace_step.as_deref().unwrap();
    let (name, version) = match step {
        "single_pass_generate" => ("single", Some("natal_reading_v1")),
        "summary_generate" => ("summary", Some("summary_provider_v1")),
        "chapter_generate" | "final_synthesis_generate" => ("chapter", Some("chapter_provider_v1")),
        "natal_explanations_prepare" => ("explanation", None),
        _ => panic!("unexpected step {step}"),
    };
    let snapshot: Value =
        serde_json::from_str(include_str!("fixtures/llm_natal_schemas.json")).unwrap();
    let mut canonical = snapshot[name]["canonical"].clone();
    let mut compiled = snapshot[name][vendor].clone();
    if name == "chapter" {
        let code = request.metadata.chapter_code.as_deref().unwrap();
        canonical["properties"]["code"]["const"] = json!(code);
        let schema = if vendor == "mistral" {
            &mut compiled["json_schema"]["schema"]
        } else {
            &mut compiled
        };
        schema["properties"]["code"]["const"] = json!(code);
    }
    if let Some(version) = version {
        let registry = SchemaRegistry::new();
        let mut actual = registry.provider_schema(version).unwrap().clone();
        if name == "chapter" {
            actual["properties"]["code"] = canonical["properties"]["code"].clone();
        }
        assert_eq!(actual, canonical, "canonical schema {step}");
    }
    assert_eq!(
        request.structured_schema.as_ref(),
        Some(&compiled),
        "compiled schema {step}"
    );
}

pub fn use_case(local: &LocalMistral) -> GenerateReadingUseCase {
    let router = ProviderRouter::new(
        build_provider_map(vec![local.provider.clone()]),
        FallbackPolicy::disabled(),
        Arc::new(ModelCapabilityRegistry::bootstrap_dev_fallback()),
        PrivacyPolicy::default(),
        Arc::new(ProviderCircuitBreaker::new(5, 60)),
        None,
    );
    GenerateReadingUseCase::new(
        router,
        PromptCompiler::new(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../prompts")),
        ResponseValidator::new(Arc::new(SchemaRegistry::new())),
        EngineDefaults {
            provider: ProviderKind::Mistral,
            model: "mistral-large-latest".into(),
        },
        ServiceLimits::default(),
        crate::llm_reference_support::test_catalog(),
        PrivacyPolicy::default(),
        true,
        None,
    )
}

pub async fn responses(requests: &[ProviderGenerationRequest]) -> Vec<String> {
    let mut responses = Vec::new();
    for request in requests {
        responses.push(
            crate::natal_reference_fixtures::response(request.clone())
                .await
                .unwrap()
                .raw_text,
        );
    }
    responses
}

fn expected_body(request: &ProviderGenerationRequest) -> Value {
    let messages = request
        .messages
        .iter()
        .map(|message| {
            let role = match message.role {
                PromptRole::System | PromptRole::Developer => "system",
                PromptRole::User => "user",
                PromptRole::Assistant => "assistant",
            };
            json!({"role": role, "content": message.content})
        })
        .collect::<Vec<_>>();
    let mut body = json!({
        "model": request.model, "messages": messages,
        "response_format": {"type": "json_schema", "json_schema": {
            "name": "structured_reading", "strict": true, "schema": request.structured_schema.as_ref().unwrap()
        }}
    });
    if let Some(temperature) = request.temperature {
        body["temperature"] = json!(temperature);
    }
    if let Some(tokens) = request.max_output_tokens {
        body["max_tokens"] = json!(tokens);
    }
    if request.safety_mode == SafetyMode::PlatformAndNative {
        body["safe_prompt"] = json!(true);
    }
    body
}

pub fn check(local: &LocalMistral, steps: &[&str]) {
    let requests = local.provider.requests.lock().unwrap();
    let bodies = local.bodies.lock().unwrap();
    assert_eq!(requests.len(), steps.len());
    assert_eq!(bodies.len(), steps.len());
    for ((request, body), step) in requests.iter().zip(bodies.iter()).zip(steps) {
        assert_eq!(request.metadata.prompt_trace_step.as_deref(), Some(*step));
        assert_eq!(request.model, "mistral-large-latest");
        check_schema(request, "mistral");
        assert!(request
            .messages
            .iter()
            .any(|m| matches!(m.role, PromptRole::System)));
        assert!(request
            .messages
            .iter()
            .any(|m| matches!(m.role, PromptRole::User)));
        assert_eq!(body, &expected_body(request));
        assert_eq!(
            body["response_format"]["json_schema"]["schema"],
            *request.structured_schema.as_ref().unwrap()
        );
    }
}
