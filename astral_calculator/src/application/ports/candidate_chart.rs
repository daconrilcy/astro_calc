use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use super::{CalculationStatus, CalculationTransactionManager};
use crate::domain::{
    AspectFact, AstrologyProfile, CalculatedChartFacts, CivilPrecision, NatalChartInput,
    RuntimeOptions,
};
use crate::shared::error::RuntimeError;

pub const CANDIDATE_FACT_VERSION: &str = "calculated_chart_v2";

/// Evidence for one Swiss source, independent of its installation directory.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CandidateSourceIdentity {
    pub body: i32,
    pub file_name: String,
    pub content_sha256: String,
    pub coverage_tt: (f64, f64),
    pub denum: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CandidateFactProvenance {
    pub astrology_profile: AstrologyProfile,
    pub civil_precision: CivilPrecision,
    pub time_model: String,
    pub tzdb_version: String,
    pub jd_tt: f64,
    pub jd_ut1: f64,
    pub sources: Vec<CandidateSourceIdentity>,
}

#[derive(Debug, Clone)]
pub struct CandidateFactIdentity {
    pub calculation_profile_version_id: i32,
    pub projection_reference_version_id: i32,
    pub provenance: CandidateFactProvenance,
}

#[derive(Debug, Clone)]
pub struct StoredCandidateChart {
    pub id: i32,
    pub status: CalculationStatus,
    pub input: NatalChartInput,
    pub input_hash: String,
    pub idempotency_key: String,
    pub options: RuntimeOptions,
    pub identity: CandidateFactIdentity,
    pub facts: CalculatedChartFacts,
}

pub struct NewCandidateChart<'a> {
    pub input: &'a NatalChartInput,
    pub options: &'a RuntimeOptions,
    pub input_hash: &'a str,
    pub idempotency_key: &'a str,
    pub execution_attempt: i32,
    pub identity: &'a CandidateFactIdentity,
}

#[async_trait]
pub trait CandidateChartStore: CalculationTransactionManager {
    /// Resolve the binding while checking calculation references only.
    async fn candidate_fact_reference(
        &self,
        tx: &mut Self::Tx,
        reference_version_id: i32,
    ) -> Result<i32, RuntimeError> {
        self.candidate_projection_reference(tx, reference_version_id)
            .await
    }

    /// Resolve and verify the explicit editorial binding before calculation.
    async fn candidate_projection_reference(
        &self,
        tx: &mut Self::Tx,
        reference_version_id: i32,
    ) -> Result<i32, RuntimeError>;

    async fn insert_candidate(
        &self,
        tx: &mut Self::Tx,
        candidate: NewCandidateChart<'_>,
    ) -> Result<i32, RuntimeError>;

    /// Locks the header; legacy and incomplete charts are never returned.
    async fn read_candidate_in_tx(
        &self,
        tx: &mut Self::Tx,
        id: i32,
    ) -> Result<Option<StoredCandidateChart>, RuntimeError>;

    /// Adds editorial labels from the explicitly bound, verified catalogue.
    async fn projection_aspects_in_tx(
        &self,
        tx: &mut Self::Tx,
        id: i32,
    ) -> Result<Vec<AspectFact>, RuntimeError>;

    async fn candidate_payload_in_tx(
        &self,
        tx: &mut Self::Tx,
        id: i32,
        product_code: &str,
        language_id: Option<i32>,
    ) -> Result<Option<crate::domain::BasicPayload>, RuntimeError>;

    async fn persist_candidate_payload(
        &self,
        tx: &mut Self::Tx,
        projection_reference_version_id: i32,
        product_code: &str,
        language_id: Option<i32>,
        payload: &crate::domain::BasicPayload,
    ) -> Result<(), RuntimeError>;
}
