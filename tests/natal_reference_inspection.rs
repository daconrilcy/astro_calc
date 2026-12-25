use crate::llm_reference_support::{test_catalog, CaptureProvider};
use astral_llm_application::{
    astro_payload_normalizer::AstroPayloadNormalizer,
    interpretation_profile_resolver::ResolvedInterpretationContext,
    prompt_compiler::PromptCompilationInput, PromptCompiler,
};
use astral_llm_domain::{
    generation_request::AudienceLevel, provider::ProviderKind, PrivacyPolicy, SafetyPolicy,
};
use std::sync::Arc;

pub async fn inspect_without_reading() {
    let provider = Arc::new(CaptureProvider::new(ProviderKind::Fake));
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/golden/simplified_natal_calculation_equinox_1990-03-21.json");
    let calculation = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let request =
        astral_llm_application::build_reading_request(&calculation, "fr", AudienceLevel::Beginner)
            .unwrap();
    let catalog = test_catalog();
    let profile = catalog
        .interpretation_profiles
        .get("natal_simplified")
        .unwrap()
        .clone();
    let ctx = ResolvedInterpretationContext {
        effective_policy: profile.to_product_generation_policy(),
        profile,
    };
    let facts = AstroPayloadNormalizer::normalize(
        &request.astro_result,
        &PrivacyPolicy::default(),
        &catalog,
        "fr",
    )
    .unwrap();
    let prompts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../prompts");
    let bundle = PromptCompiler::new(prompts)
        .compile(PromptCompilationInput {
            request: &request,
            safety_policy: &SafetyPolicy::mandatory(),
            astro_facts: &facts,
            selected_domains: &["identity".into()],
            chapter_code: Some("ambiguous_core_identity"),
            chapter_evidence_pack: None,
            catalog: &catalog,
            interpretation: Some(&ctx),
            repair_instruction: None,
        })
        .unwrap();
    assert!(bundle
        .task_instructions
        .contains("SIMPLIFIED NATAL CONSTRAINTS"));
    assert!(bundle.data_payload.get("llm_controls").is_some());
    assert!(provider.requests.lock().await.is_empty());
}
