//! Module astral_calculator\src\engine\response.rs du moteur astral_calculator.

use serde::{Deserialize, Serialize};

use crate::domain::BasicPayload;
use crate::engine::projection::LlmProjectionNatalV1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
/// Structure EngineCalculationResult.
pub struct EngineCalculationResult {
    pub status: String,
    pub chart_calculation_id: i32,
    pub engine_version: String,
    pub ephemeris_version: String,
    pub raw_payload_contract_version: String,
    pub llm_projection_contract_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
/// Structure EngineAuditPayload.
pub struct EngineAuditPayload {
    pub contract_version: String,
    pub payload: BasicPayload,
}

/// Exact calculation with an independently assembled fact view.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CandidateNatalResponse {
    pub calculation_result: EngineCalculationResult,
    pub facts: crate::engine::facts::NatalFacts,
    pub audit_payload: EngineAuditPayload,
    pub llm_payload: LlmProjectionNatalV1,
}
