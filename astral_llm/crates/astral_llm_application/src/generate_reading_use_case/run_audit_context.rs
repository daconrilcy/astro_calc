use astral_llm_domain::{EngineDefaults, GenerateReadingRequest};
use chrono::{DateTime, Utc};

use crate::reading_persistence::hash_json_value;

#[derive(Debug, Clone)]
pub(super) struct RunAuditContext {
    pub(super) request_id: Option<String>,
    pub(super) idempotency_key: Option<String>,
    pub(super) product_code: String,
    pub(super) user_language: String,
    pub(super) astro_contract_version: String,
    pub(super) output_schema_version: String,
    pub(super) provider_requested: String,
    pub(super) model_requested: String,
    pub(super) generation_mode: String,
    pub(super) safety_policy_version: String,
    pub(super) input_hash: String,
    pub(super) created_at: DateTime<Utc>,
}

impl RunAuditContext {
    pub(super) fn from_request(
        request: &GenerateReadingRequest,
        defaults: &EngineDefaults,
    ) -> Self {
        Self {
            request_id: request.request_id.clone(),
            idempotency_key: request.idempotency_key.clone(),
            product_code: request.product_context.product_code.clone(),
            user_language: request.product_context.user_language.clone(),
            astro_contract_version: request.astro_result.contract_version.clone(),
            output_schema_version: request.response_contract.output_schema_version.clone(),
            provider_requested: request
                .engine
                .provider
                .clone()
                .unwrap_or_else(|| defaults.provider.clone())
                .as_str()
                .to_string(),
            model_requested: request
                .engine
                .model
                .clone()
                .unwrap_or_else(|| defaults.model.clone()),
            generation_mode: request
                .response_contract
                .generation_mode
                .as_str()
                .to_string(),
            safety_policy_version: "product_default".into(),
            input_hash: hash_json_value(&serde_json::to_value(request).unwrap_or_default()),
            created_at: Utc::now(),
        }
    }
}
