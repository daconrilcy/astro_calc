//! Candidate horoscope capability, separate from the historical contract.

use std::collections::HashMap;

use async_trait::async_trait;

use super::HoroscopeService;
use crate::application::chart_context::CandidateChartReader;
use crate::application::ports::{
    CalculationProfileReader, CandidateChartStore, HoroscopeBuilderCatalog, HoroscopeCatalog,
    NatalCalculationStore, NatalReferenceStore, ReferenceSystemResolver,
};
use crate::astrology::ephemeris::EphemerisEngine;
use crate::domain::{CandidateRequest, RuntimeOptions};
use crate::features::horoscope::{
    HoroscopeCalculationRequest, HoroscopeCalculationResponse, HoroscopePeriodCalculationRequest,
    HoroscopePeriodCalculationResponse,
};
use crate::shared::error::RuntimeError;

/// Facts and the selected reading for the same horoscope calculation.
#[derive(serde::Serialize)]
pub struct CandidateHoroscopeResponse<P> {
    pub contract_version: &'static str,
    pub facts: serde_json::Value,
    pub projection: P,
}

#[async_trait]
pub trait CandidateHoroscopeCapability: Send + Sync {
    async fn candidate_daily(
        &self,
        request: CandidateRequest<HoroscopeCalculationRequest>,
        offsets: &HashMap<String, i32>,
        client_scope: &str,
        options: &RuntimeOptions,
    ) -> Result<CandidateHoroscopeResponse<HoroscopeCalculationResponse>, RuntimeError>;

    async fn candidate_period(
        &self,
        request: CandidateRequest<HoroscopePeriodCalculationRequest>,
        client_scope: &str,
        options: &RuntimeOptions,
        house_system: Option<&str>,
    ) -> Result<CandidateHoroscopeResponse<HoroscopePeriodCalculationResponse>, RuntimeError>;
}

#[async_trait]
impl<C, H, R, E> CandidateHoroscopeCapability for HoroscopeService<C, H, R, E>
where
    C: CandidateChartReader + CandidateChartStore + NatalCalculationStore + Send + Sync,
    H: HoroscopeCatalog + HoroscopeBuilderCatalog + Send + Sync,
    R: ReferenceSystemResolver + NatalReferenceStore + CalculationProfileReader + Send + Sync,
    E: EphemerisEngine + Send + Sync + 'static,
{
    async fn candidate_daily(
        &self,
        request: CandidateRequest<HoroscopeCalculationRequest>,
        offsets: &HashMap<String, i32>,
        client_scope: &str,
        options: &RuntimeOptions,
    ) -> Result<CandidateHoroscopeResponse<HoroscopeCalculationResponse>, RuntimeError> {
        let id = linked_chart_id(&request.input.chart_calculation_id)?;
        let context = self
            .load_candidate_context_with_house(
                id,
                &request.selection,
                options,
                client_scope,
                request.input.house_system_code.as_deref(),
            )
            .await?;
        let facts = context
            .calculate_daily_facts(&request.input, offsets)
            .await?;
        let projection = facts.project_daily(&request.input, offsets)?;
        Ok(CandidateHoroscopeResponse {
            contract_version: "horoscope_calculation_response_v2",
            facts: serde_json::to_value(facts)?,
            projection,
        })
    }

    async fn candidate_period(
        &self,
        request: CandidateRequest<HoroscopePeriodCalculationRequest>,
        client_scope: &str,
        options: &RuntimeOptions,
        house_system: Option<&str>,
    ) -> Result<CandidateHoroscopeResponse<HoroscopePeriodCalculationResponse>, RuntimeError> {
        let id = linked_chart_id(&request.input.chart_calculation_id)?;
        let context = self
            .load_candidate_context_with_house(
                id,
                &request.selection,
                options,
                client_scope,
                house_system,
            )
            .await?;
        if let Some(code) = house_system {
            let house = context.local_house_systems.get(code);
            if house.map(|system| system.id) != Some(context.chart().input.house_system_id) {
                return Err(RuntimeError::InvalidEngineRequest(
                    "linked chart house system mismatch".into(),
                ));
            }
        }
        let facts = context.calculate_period_facts(&request.input).await?;
        let projection = facts.project_period(&request.input)?;
        Ok(CandidateHoroscopeResponse {
            contract_version: "horoscope_period_calculation_response_v2",
            facts: serde_json::to_value(facts)?,
            projection,
        })
    }
}

fn linked_chart_id(raw: &str) -> Result<i32, RuntimeError> {
    raw.parse::<i32>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or_else(|| RuntimeError::InvalidEngineRequest("invalid linked chart id".into()))
}
