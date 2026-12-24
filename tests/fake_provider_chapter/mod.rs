use std::time::Duration;

use astral_llm_domain::provider::SafetyMode;
use astral_llm_providers::{
    FakeProvider, GenerationMetadata, LlmProvider, PromptMessage, PromptRole,
    ProviderGenerationRequest,
};
use serde_json::{json, Value};

async fn basis_for(block: Value) -> Value {
    let request = ProviderGenerationRequest {
        model: "fake-model".into(),
        messages: vec![PromptMessage {
            role: PromptRole::User,
            content: format!(
                "--- BEGIN ASTRO DATA (read-only) ---\n{block}\n--- END ASTRO DATA ---"
            ),
        }],
        structured_schema: None,
        reasoning_effort: None,
        temperature: None,
        max_output_tokens: None,
        safety_mode: SafetyMode::PlatformRulesOnly,
        timeout: Duration::from_secs(30),
        metadata: GenerationMetadata {
            run_id: "test".into(),
            request_id: None,
            product_code: "natal_prompter".into(),
            chapter_code: Some("communication_mind".into()),
            prompt_trace_step: None,
            prompt_trace_attempt: None,
            prompt_family: None,
            prompt_version: None,
        },
    };
    FakeProvider
        .generate(request)
        .await
        .unwrap()
        .parsed_json
        .unwrap()["astro_basis"]
        .clone()
}

#[tokio::test]
async fn pack_uses_distinct_interpretive_ids_in_tier_order() {
    let basis = basis_for(json!({
        "_type": "chapter_evidence_pack", "chapter_focus": "communication_mind",
        "core": [{"fact_id": "domain_score:communication_mind"}, {"fact_id": "aspect:first"}],
        "supporting": [{"fact_id": "aspect:first"}, {"fact_id": "placement:second"}],
        "nuance": [{"fact_id": "placement:third"}],
        "neutral_explanations": {"items": [{"fact_id": "placement:outside"}]}
    }))
    .await;
    assert_eq!(basis.as_array().unwrap().len(), 2);
    assert_eq!(basis[0]["fact_id"], "aspect:first");
    assert_eq!(basis[1]["fact_id"], "placement:second");
}

#[tokio::test]
async fn insufficient_chapter_evidence_never_creates_a_reference() {
    let basis = basis_for(json!({
        "_type": "chapter_evidence_pack", "chapter_focus": "communication_mind",
        "core": [{"fact_id": "domain_score:communication_mind"}],
        "supporting": [], "nuance": [],
        "neutral_explanations": {"items": [{"fact_id": "placement:outside"}]}
    }))
    .await;
    assert!(basis.is_null() || basis.as_array().is_some_and(Vec::is_empty));
}

#[tokio::test]
async fn normalized_chapter_does_not_borrow_neutral_explanations() {
    let basis = basis_for(json!({
        "_type": "normalized_astro_facts", "chapter_focus": "communication_mind",
        "facts": [{"id": "signal:aspect:moon:pluto:trine", "usage": "interpretive_basis"}],
        "neutral_explanations": {"items": [{"fact_id": "placement:sun:gemini:house:9"}]}
    }))
    .await;
    assert_eq!(basis.as_array().unwrap().len(), 1);
    assert_eq!(basis[0]["fact_id"], "signal:aspect:moon:pluto:trine");
}
