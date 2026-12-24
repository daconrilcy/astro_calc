use astral_contracts::{
    AstrologyProfile, BirthInputCommon, NatalRequestContext, QualityMetadataCommon,
    ResponseMetadataCommon,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NatalReadingRequestV3 {
    pub request_contract_version: String,
    pub context: NatalRequestContext,
    pub astrology_profile: AstrologyProfile,
    pub reference_version_id: i32,
    pub birth: BirthInputCommon,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NatalReadingResponseV3 {
    pub metadata: ResponseMetadataCommon,
    pub quality: QualityMetadataCommon,
    pub calculation: Value,
    pub reading_status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reading: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explanations: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debug: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub llm_request: Option<Value>,
}
