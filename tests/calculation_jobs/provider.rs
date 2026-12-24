use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

use astral_llm_application::{
    build_provider_map, shared_reading_persistence, GenerateReadingUseCase,
    ModelCapabilityRegistry, PromptCompiler, ProviderCircuitBreaker, ProviderRouter,
    ResponseValidator, SchemaRegistry,
};
use astral_llm_domain::{FallbackPolicy, PrivacyPolicy, ProviderKind};
use astral_llm_infra::{enrich_catalog_from_bootstrap, load_canonical_catalog};
use astral_llm_providers::{
    FakeProvider, LlmProvider, LlmProviderError, ProviderGenerationRequest,
    ProviderGenerationResponse,
};
use async_trait::async_trait;
use sqlx::PgPool;

#[derive(Default)]
pub struct CountingProvider {
    calls: AtomicUsize,
    angle_copies: AtomicUsize,
}

impl CountingProvider {
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    pub fn angle_copies(&self) -> usize {
        self.angle_copies.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl LlmProvider for CountingProvider {
    fn kind(&self) -> ProviderKind {
        FakeProvider.kind()
    }
    fn capabilities(&self) -> astral_llm_domain::provider::ProviderCapabilities {
        FakeProvider.capabilities()
    }
    async fn generate(
        &self,
        request: ProviderGenerationRequest,
    ) -> Result<ProviderGenerationResponse, LlmProviderError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let basis = admissible_basis(&request);
        let mut response = FakeProvider.generate(request).await?;
        if let (Some(basis), Some(body)) = (basis, response.parsed_json.as_mut()) {
            if body.get("astro_basis").is_some() {
                if contains_angle(&basis) {
                    self.angle_copies.fetch_add(1, Ordering::SeqCst);
                }
                body["astro_basis"] = basis.into();
            } else if let Some(chapters) = body["chapters"].as_array_mut() {
                if contains_angle(&basis) {
                    self.angle_copies.fetch_add(1, Ordering::SeqCst);
                }
                for chapter in chapters {
                    chapter["astro_basis"] = basis.clone().into();
                }
            }
            response.raw_text = body.to_string();
        }
        Ok(response)
    }
}

fn contains_angle(basis: &serde_json::Value) -> bool {
    basis.as_array().is_some_and(|items| {
        items.iter().any(|item| {
            item["fact_id"]
                .as_str()
                .is_some_and(|id| id.contains(":ic:"))
        })
    })
}

fn admissible_basis(request: &ProviderGenerationRequest) -> Option<serde_json::Value> {
    let data = request
        .messages
        .iter()
        .filter_map(|message| prompt_data(&message.content))
        .max_by_key(|value| value["_type"] == "chapter_evidence_pack")?;
    // The native fake already follows the explicit simplified-reading controls.
    if data.get("llm_controls").is_some() {
        return None;
    }
    let mut basis = Vec::new();
    if data["_type"] == "chapter_evidence_pack" {
        for tier in ["core", "supporting", "nuance"] {
            if let Some(items) = data[tier].as_array() {
                for item in items {
                    if let Some(id) = item["fact_id"].as_str() {
                        basis.push(basis_item(id, tier));
                    }
                }
            }
        }
    } else if let Some(items) = data["facts"].as_array() {
        let ids = items
            .iter()
            .filter_map(|item| item["id"].as_str())
            .filter(|id| !id.starts_with("domain_score:"));
        // Copy an angle identifier verbatim when one is available.
        for id in ids
            .clone()
            .filter(|id| id.contains(":ic:"))
            .chain(ids.filter(|id| !id.contains(":ic:")))
            .take(4)
        {
            basis.push(basis_item(id, "core"));
        }
    }
    (!basis.is_empty()).then_some(serde_json::Value::Array(basis))
}

fn basis_item(id: &str, role: &str) -> serde_json::Value {
    serde_json::json!({"fact_id": id, "label": null, "factor": "placement", "interpretive_role": role})
}

fn prompt_data(content: &str) -> Option<serde_json::Value> {
    let start = content.find("--- BEGIN ASTRO DATA")?;
    let json_start = content[start..].find('{')? + start;
    let data = serde_json::Deserializer::from_str(&content[json_start..])
        .into_iter::<serde_json::Value>()
        .next()?
        .ok()?;
    matches!(
        data["_type"].as_str(),
        Some("chapter_evidence_pack" | "normalized_astro_facts")
    )
    .then_some(data)
}

pub async fn use_case(pool: &PgPool) -> (Arc<GenerateReadingUseCase>, Arc<CountingProvider>) {
    ensure_catalog_prerequisites(pool).await;
    let provider = Arc::new(CountingProvider::default());
    let mut catalog = load_canonical_catalog(pool).await;
    enrich_catalog_from_bootstrap(&mut catalog);
    for profile in catalog.interpretation_profiles.values_mut() {
        profile.document.chapter_models.default_provider = "fake".into();
        profile.document.chapter_models.default_model = "fake-model".into();
        profile.document.chapter_models.summary_model = Some("fake-model".into());
    }
    for policy in &mut catalog.product_generation_policies {
        policy.default_provider = Some(ProviderKind::Fake);
        policy.default_model = Some("fake-model".into());
        policy.economic_model = Some("fake-model".into());
    }
    let privacy = PrivacyPolicy::default();
    let persistence = shared_reading_persistence(Arc::new(astral_llm_infra::RunPersistence::new(
        pool.clone(),
    )));
    let router = ProviderRouter::new(
        build_provider_map(vec![provider.clone()]),
        FallbackPolicy::disabled(),
        Arc::new(ModelCapabilityRegistry::bootstrap()),
        privacy.clone(),
        Arc::new(ProviderCircuitBreaker::new(5, 60)),
        Some(persistence.clone()),
    );
    let schemas = Arc::new(SchemaRegistry::new());
    let config = astral_llm_infra::AppConfig::try_from_env().unwrap();
    let use_case = GenerateReadingUseCase::new(
        router,
        PromptCompiler::new(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../prompts")),
        ResponseValidator::new(schemas),
        astral_llm_domain::EngineDefaults {
            provider: ProviderKind::Fake,
            model: "fake-model".into(),
        },
        config.limits,
        Arc::new(catalog),
        privacy,
        false,
        Some(persistence),
    );
    (Arc::new(use_case), provider)
}

async fn ensure_catalog_prerequisites(pool: &PgPool) {
    let scripts = [
        (
            "llm_astrological_domains",
            include_str!("../../astral_llm/crates/astral_llm_infra/sql/llm_canonical.sql"),
        ),
        (
            "llm_writing_locales",
            include_str!("../../astral_llm/crates/astral_llm_infra/sql/llm_i18n_canonical.sql"),
        ),
        (
            "llm_evidence_kind_definitions",
            include_str!("../../astral_llm/crates/astral_llm_infra/sql/llm_evidence_canonical.sql"),
        ),
        (
            "llm_interpretation_profiles",
            include_str!(
                "../../astral_llm/crates/astral_llm_infra/sql/llm_interpretation_profiles.sql"
            ),
        ),
    ];
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock(78190344)")
        .execute(&mut *tx)
        .await
        .unwrap();
    for (table, script) in scripts {
        let exists: bool = sqlx::query_scalar("SELECT to_regclass($1) IS NOT NULL")
            .bind(format!("public.{table}"))
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        if !exists {
            sqlx::raw_sql(script).execute(&mut *tx).await.unwrap();
        }
    }
    tx.commit().await.unwrap();
}
