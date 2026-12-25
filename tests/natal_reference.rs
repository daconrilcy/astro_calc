use crate::llm_reference_support::{self as support, Calculator, CaptureProvider};
use astral_llm_application::core::calculator::CalculatorReply;
use astral_llm_application::{
    IntegrationJobExecutor, UnifiedReadingOutcome, ValidatedIntegrationJob,
};
use astral_llm_domain::integration::CalculationMode;
use astral_llm_domain::{
    generation_request::AudienceLevel, generation_response::GenerateReadingResponse,
    output_contract::GenerationMode, provider::ProviderKind,
};
use astral_llm_providers::ProviderGenerationRequest;
use serde_json::{json, Value};
use std::sync::Arc;

fn reading_request(mode: GenerationMode) -> astral_llm_domain::GenerateReadingRequest {
    let mut request = support::sample_request(mode);
    if matches!(mode, GenerationMode::ChapterOrchestrated) {
        let engine = load_json(
            "contracts/integration/examples/natal_calculation_response_v2.paris_1990.json",
        );
        let rich = astral_llm_application::engine_reading::build_reading_request_from_engine(
            &engine,
            "natal_premium_plus",
            "fr",
            AudienceLevel::Beginner,
            None,
            None,
        )
        .unwrap();
        request.astro_result = rich.astro_result;
        request.product_context.interpretation_profile_code = Some("natal_premium_plus".into());
    }
    request
}

fn assert_capture(request: &ProviderGenerationRequest, step: &str) {
    assert_eq!(request.metadata.prompt_trace_step.as_deref(), Some(step));
    assert!(!request.model.is_empty());
    assert!(!request.messages.is_empty());
    assert!(request.messages.iter().all(|m| !m.content.is_empty()));
    assert!(
        request.structured_schema.is_some(),
        "{step} must request structured output"
    );
    assert!(request.max_output_tokens.is_some());
    assert!(!request.timeout.is_zero());
}

pub async fn reading_routes() {
    for mode in [
        GenerationMode::ChapterOrchestrated,
        GenerationMode::SinglePass,
    ] {
        let provider = Arc::new(CaptureProvider::new(ProviderKind::Fake));
        let use_case = support::use_case(provider.clone());
        let request = reading_request(mode);
        let output = use_case.execute(request).await;
        assert_aggregate(&output, mode);
        let captured = provider.requests.lock().await;
        let steps: Vec<_> = captured
            .iter()
            .map(|r| r.metadata.prompt_trace_step.as_deref().unwrap())
            .collect();
        if matches!(mode, GenerationMode::SinglePass) {
            assert_eq!(steps, ["single_pass_generate"]);
            assert_capture(&captured[0], "single_pass_generate");
        } else {
            assert_eq!(steps.len(), 10, "{steps:?}");
            assert!(
                steps[..8].iter().all(|s| *s == "chapter_generate"),
                "{steps:?}"
            );
            assert_eq!(steps[8..], ["summary_generate", "final_synthesis_generate"]);
            for request in captured.iter() {
                assert_capture(
                    request,
                    request.metadata.prompt_trace_step.as_deref().unwrap(),
                );
            }
            let codes: Vec<_> = captured[..8]
                .iter()
                .map(|r| r.metadata.chapter_code.as_deref().unwrap())
                .collect();
            assert_eq!(
                codes,
                [
                    "identity",
                    "emotional_life",
                    "relationships",
                    "career",
                    "resources",
                    "family_roots",
                    "communication_mind",
                    "growth_path"
                ]
            );
        }
    }
}

fn assert_aggregate(output: &GenerateReadingResponse, mode: GenerationMode) {
    let GenerateReadingResponse::Success { reading, .. } = output else {
        panic!("expected successful aggregate: {output:?}");
    };
    assert_eq!(reading.quality.generation_mode, mode);
    assert!(!reading.summary.short_text.is_empty());
    if matches!(mode, GenerationMode::ChapterOrchestrated) {
        let codes: Vec<_> = reading
            .chapters
            .iter()
            .map(|chapter| chapter.code.as_str())
            .collect();
        assert_eq!(
            codes,
            [
                "identity",
                "emotional_life",
                "relationships",
                "career",
                "resources",
                "family_roots",
                "communication_mind",
                "growth_path",
                "synthesis"
            ]
        );
    }
}

fn job(code: &str, profile: &str, payload: Value) -> ValidatedIntegrationJob {
    ValidatedIntegrationJob {
        service_code: code.into(),
        profile_code: profile.into(),
        envelope: Value::Null,
        payload,
        user_language: "fr".into(),
        audience_level: "beginner".into(),
    }
}

fn load_json(path: &str) -> Value {
    serde_json::from_str(
        &std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../..")
                .join(path),
        )
        .unwrap(),
    )
    .unwrap()
}

async fn from_payload(status: &str) {
    let mut capture = CaptureProvider::new(ProviderKind::Fake);
    capture.fail_explanations = status == "unavailable";
    let provider = Arc::new(capture);
    let use_case = support::use_case(provider.clone());
    let calc = Calculator::new(CalculatorReply::Progress {
        cursor: 1,
        total: 2,
    });
    let mut request = support::sample_request(GenerationMode::SinglePass);
    request.astro_result.data = json!({"planets":{"sun":{"house":10,"sign":"taurus"},"moon":{"house":6,"sign":"capricorn"}}});
    let payload = serde_json::to_value(request).unwrap();
    let service = support::service(
        "natal_basic_from_payload",
        "interpretation_only",
        CalculationMode::None,
        "generate_reading_request_v1",
    );
    let result = IntegrationJobExecutor::new(&calc, &use_case)
        .execute(
            &service,
            &job("natal_basic_from_payload", "natal_basic", payload),
            Some("reference-run"),
        )
        .await
        .unwrap();
    assert!(calc.calls.lock().await.is_empty());
    let UnifiedReadingOutcome::Reading {
        explanations,
        reading,
        ..
    } = result.outcome
    else {
        panic!("expected reading")
    };
    assert!(
        matches!(reading, GenerateReadingResponse::Success { .. }),
        "{reading:?}"
    );
    assert_eq!(explanations.unwrap()["status"], status);
    let captured = provider.requests.lock().await;
    assert_eq!(
        captured
            .last()
            .unwrap()
            .metadata
            .prompt_trace_step
            .as_deref(),
        Some("single_pass_generate")
    );
    assert_eq!(captured.len(), 2);
    assert_capture(&captured[0], "natal_explanations_prepare");
    assert!(captured[1]
        .messages
        .iter()
        .any(|m| m.content.contains("neutral_explanations")));
}

async fn calculate(
    code: &str,
    mode: CalculationMode,
    contract: &str,
    reply: CalculatorReply,
) -> (UnifiedReadingOutcome, usize) {
    let catalog = load_json("json_db/llm_integration_services.json");
    let payload = catalog["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["service_code"] == code)
        .unwrap()["example_request_json"]["payload"]
        .clone();
    let provider = Arc::new(CaptureProvider::new(ProviderKind::Fake));
    let use_case = support::use_case(provider.clone());
    let calc = Calculator::new(reply);
    let svc = support::service(
        code,
        if code == "natal_basic" {
            "legacy_unified"
        } else {
            "unified_from_birth"
        },
        mode,
        contract,
    );
    let result = IntegrationJobExecutor::new(&calc, &use_case)
        .execute(
            &svc,
            &job(code, &svc.profile_code, payload),
            Some("reference-run"),
        )
        .await
        .unwrap();
    assert_eq!(
        *calc.calls.lock().await,
        [if code == "natal_basic" {
            "full"
        } else {
            "simplified"
        }]
    );
    let count = provider.requests.lock().await.len();
    (result.outcome, count)
}

pub async fn explanations_and_calculations() {
    from_payload("complete").await;
    from_payload("unavailable").await;
    for (code, mode, contract, ready) in [
        (
            "natal_basic",
            CalculationMode::FullNatal,
            "astro_engine_request_v2",
            load_json(
                "contracts/integration/examples/natal_calculation_response_v2.paris_1990.json",
            ),
        ),
        (
            "natal_simplified",
            CalculationMode::SimplifiedNatal,
            "astro_simplified_natal_request_v2",
            load_json("tests/golden/simplified_natal_calculation_stable_1990-06-15.json"),
        ),
    ] {
        check_calculation(code, mode, contract, ready).await;
    }
}

async fn check_calculation(code: &str, mode: CalculationMode, contract: &str, ready: Value) {
    let (progress, count) = calculate(
        code,
        mode,
        contract,
        CalculatorReply::Progress {
            cursor: 1,
            total: 2,
        },
    )
    .await;
    assert!(
        matches!(progress, UnifiedReadingOutcome::Progress(ref value) if *value == json!({"cursor":1,"total":2}))
    );
    assert_eq!(count, 0);
    let (uncertain, count) = calculate(
        code,
        mode,
        contract,
        CalculatorReply::Complete(json!({"status":"complete","result":{"facts":{}}})),
    )
    .await;
    assert!(
        matches!(uncertain, UnifiedReadingOutcome::Json(ref value) if value["reading_status"] == "unavailable" && value["reading"].is_null())
    );
    assert_eq!(count, 0);
    let (reading, count) = calculate(code, mode, contract, CalculatorReply::Complete(ready)).await;
    assert!(
        matches!(
            reading,
            UnifiedReadingOutcome::Reading {
                reading: GenerateReadingResponse::Success { .. },
                ..
            }
        ),
        "{reading:?}"
    );
    assert!(count > 0);
}

pub async fn explanation_transport() {
    for unavailable in [false, true] {
        explanation_case(unavailable).await;
    }
}

async fn explanation_case(unavailable: bool) {
    use crate::natal_reference_openai as openai;

    let mut request = support::sample_request(GenerationMode::SinglePass);
    request.request_id = Some("natal-reference-sentinel".into());
    request.astro_result.data = json!({"planets":{"sun":{"house":10,"sign":"taurus"},"moon":{"house":6,"sign":"capricorn"}}});
    let mut capture = CaptureProvider::new(ProviderKind::Fake);
    capture.fail_explanations = unavailable;
    let capture = Arc::new(capture);
    let fake = support::use_case(capture.clone());
    let service = support::service(
        "natal_basic_from_payload",
        "interpretation_only",
        CalculationMode::None,
        "generate_reading_request_v1",
    );
    let calc = Calculator::new(CalculatorReply::Progress {
        cursor: 1,
        total: 2,
    });
    let payload = serde_json::to_value(&request).unwrap();
    let reference = IntegrationJobExecutor::new(&calc, &fake)
        .execute(
            &service,
            &job("natal_basic_from_payload", "natal_basic", payload),
            Some("reference-run"),
        )
        .await
        .unwrap();
    let UnifiedReadingOutcome::Reading {
        explanations: reference_explanations,
        ..
    } = reference.outcome
    else {
        panic!("expected reference reading")
    };
    let captured = capture.requests.lock().await.clone();
    assert_eq!(captured.len(), 2);
    let mut responses = Vec::new();
    for (index, item) in captured.iter().enumerate() {
        if unavailable && index == 0 {
            responses.push(None);
        } else {
            responses.push(Some(
                crate::natal_reference_fixtures::response(item.clone())
                    .await
                    .unwrap()
                    .raw_text,
            ));
        }
    }
    let local = openai::LocalOpenAi::new(responses);
    request.engine.provider = Some(ProviderKind::OpenAi);
    request.engine.model = Some("gpt-5-mini".into());
    let payload = serde_json::to_value(request).unwrap();
    let use_case = openai::use_case(&local);
    let result = IntegrationJobExecutor::new(&calc, &use_case)
        .execute(
            &service,
            &job("natal_basic_from_payload", "natal_basic", payload),
            Some("reference-run"),
        )
        .await
        .unwrap();
    assert!(calc.calls.lock().await.is_empty());
    assert_explanation_result(result.outcome, reference_explanations, unavailable, &local);
}

fn assert_explanation_result(
    outcome: UnifiedReadingOutcome,
    reference_explanations: Option<Value>,
    unavailable: bool,
    local: &crate::natal_reference_openai::LocalOpenAi,
) {
    use crate::natal_reference_openai as openai;
    let UnifiedReadingOutcome::Reading {
        explanations,
        reading,
        ..
    } = outcome
    else {
        panic!("expected reading")
    };
    assert_eq!(
        explanations.as_ref().unwrap()["status"],
        if unavailable {
            "unavailable"
        } else {
            "complete"
        }
    );
    if !unavailable {
        let items = explanations.as_ref().unwrap()["items"].as_array().unwrap();
        let ids: Vec<_> = items
            .iter()
            .map(|item| item["fact_id"].as_str().unwrap())
            .collect();
        assert_eq!(
            ids,
            [
                "placement:sun:taurus:house:10",
                "placement:moon:capricorn:house:6"
            ]
        );
        assert_eq!(
            explanations.as_ref().unwrap()["items"],
            reference_explanations.unwrap()["items"]
        );
    }
    let GenerateReadingResponse::Success { token_usage, .. } = reading else {
        panic!("reading failed: {reading:?}")
    };
    let usage = token_usage.unwrap();
    assert_eq!(usage.summary.input_tokens, Some(100));
    assert_eq!(usage.summary.output_tokens, Some(200));
    let response_usage = local.provider.usage.lock().unwrap();
    assert_eq!(
        *response_usage,
        [
            if unavailable {
                None
            } else {
                Some((Some(100), Some(200)))
            },
            Some((Some(100), Some(200)))
        ]
    );
    let requests = local.provider.requests.lock().unwrap();
    let bodies = local.bodies.lock().unwrap();
    assert_eq!(requests.len(), 2);
    assert_eq!(bodies.len(), 2);
    for ((request, body), step) in requests
        .iter()
        .zip(bodies.iter())
        .zip(["natal_explanations_prepare", "single_pass_generate"])
    {
        assert_eq!(request.metadata.prompt_trace_step.as_deref(), Some(step));
        assert_eq!(request.model, "gpt-5-mini");
        transport::check_schema(request, "openai");
        assert_eq!(*body, openai::expected_body(request));
    }
    assert!(requests[1]
        .messages
        .iter()
        .any(|message| message.content.contains("neutral_explanations")));
}

use crate::natal_reference_transport as transport;
use crate::reference_transport::LocalMistral;

pub async fn reading_transport() {
    for mode in [
        GenerationMode::ChapterOrchestrated,
        GenerationMode::SinglePass,
    ] {
        let capture = Arc::new(CaptureProvider::new(ProviderKind::Fake));
        let fake = support::use_case(capture.clone());
        let request = reading_request(mode);
        let result = fake.execute(request.clone()).await;
        assert!(matches!(result, GenerateReadingResponse::Success { .. }));
        let captured = capture.requests.lock().await.clone();
        let local = LocalMistral::new(transport::responses(&captured).await);
        let mut request = request;
        request.engine.provider = Some(ProviderKind::Mistral);
        request.engine.model = Some("mistral-large-latest".into());
        let result = transport::use_case(&local).execute(request).await;
        assert_aggregate(&result, mode);
        let GenerateReadingResponse::Success { token_usage, .. } = &result else {
            unreachable!()
        };
        let usage = token_usage.as_ref().unwrap();
        let attempts = u32::try_from(captured.len()).unwrap();
        assert_eq!(usage.summary.input_tokens, Some(attempts * 100));
        assert_eq!(usage.summary.output_tokens, Some(attempts * 200));
        if matches!(mode, GenerationMode::SinglePass) {
            transport::check(&local, &["single_pass_generate"]);
        } else {
            let mut steps = vec!["chapter_generate"; 8];
            steps.extend(["summary_generate", "final_synthesis_generate"]);
            transport::check(&local, &steps);
        }
    }
}
