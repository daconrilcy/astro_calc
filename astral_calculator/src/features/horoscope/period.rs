//! Module astral_calculator\src\features\horoscope\period.rs du moteur astral_calculator.

use std::collections::HashSet;

use crate::shared::error::RuntimeError;
use crate::shared::time::{normalize_rfc3339_utc, parse_rfc3339};

use super::application::horoscope_service::HoroscopeCandidateContext;
use super::contracts::{HoroscopeFactsView, HoroscopeInstantPlan};
use super::{
    HoroscopePeriodCalculationRequest, HoroscopePeriodCalculationResponse, HoroscopePeriodSnapshot,
};
use crate::astrology::ephemeris::EphemerisEngine;

impl<E: EphemerisEngine + Send + Sync + 'static> HoroscopeCandidateContext<E> {
    /// Calculate the complete period before selecting its reading.
    pub async fn calculate_period_facts(
        &self,
        request: &HoroscopePeriodCalculationRequest,
    ) -> Result<HoroscopeFactsView, RuntimeError> {
        let plan = self
            .period_plan(request)
            .map_err(RuntimeError::InvalidEngineRequest)?;
        self.calculate_instant_plan(plan, HoroscopeFactsView::request_identity(request)?)
            .await
    }
}

impl HoroscopeFactsView {
    /// Select a period reading from the facts of this exact request.
    pub fn project_period(
        &self,
        request: &HoroscopePeriodCalculationRequest,
    ) -> Result<HoroscopePeriodCalculationResponse, RuntimeError> {
        self.check_request(request)?;
        let plan =
            HoroscopeInstantPlan::period(request).map_err(RuntimeError::InvalidEngineRequest)?;
        let mut snapshots = Vec::new();
        for instant in plan.instants() {
            let facts = self.require_instant(instant)?;
            let projected = self.project_instant(facts)?;
            snapshots.push(HoroscopePeriodSnapshot {
                snapshot_key: instant.key().into(),
                date: instant.date().to_string(),
                reference_datetime_utc: instant.utc().to_rfc3339(),
                sky_snapshot: projected.sky,
                moon_context: projected.moon,
                transits_to_natal: projected.transits,
                current_sky_aspects: projected.sky_aspects,
                natal_house_activations: projected.houses,
                calculation_warnings: Vec::new(),
            });
        }
        let evidence_keys = snapshots
            .iter()
            .flat_map(|s| &s.transits_to_natal)
            .map(|fact| fact.evidence_key.clone())
            .collect();
        let mut scan_plan = request.scan_plan.clone();
        scan_plan.snapshots.sort_by_key(|snapshot| {
            plan.instants()
                .iter()
                .position(|instant| instant.key() == snapshot.snapshot_key)
        });
        let identity = Self::request_identity(request)?;
        Ok(HoroscopePeriodCalculationResponse {
            contract_version: "horoscope_period_calculation_response".into(),
            service_code: request.service_code.clone(),
            period_resolution: identity["period_resolution"].clone(),
            scan_plan,
            snapshots,
            calculation_warnings: Vec::new(),
            evidence_keys,
        })
    }
}

/// Fonction normalize_horoscope_period_request_utc.
pub fn normalize_horoscope_period_request_utc(
    mut request: HoroscopePeriodCalculationRequest,
) -> Result<HoroscopePeriodCalculationRequest, String> {
    normalize_period_resolution_utc_field(&mut request.period_resolution, "start_datetime_utc")?;
    normalize_period_resolution_utc_field(&mut request.period_resolution, "end_datetime_utc")?;
    for snapshot in &mut request.scan_plan.snapshots {
        snapshot.reference_datetime_utc = normalize_rfc3339_utc(&snapshot.reference_datetime_utc)?;
    }
    validate_horoscope_period_request_scan_plan(&request)?;
    Ok(request)
}

fn normalize_period_resolution_utc_field(
    period_resolution: &mut serde_json::Value,
    field: &str,
) -> Result<(), String> {
    let raw = period_resolution
        .get(field)
        .and_then(|value| value.as_str())
        .ok_or_else(|| format!("missing period_resolution.{field}"))?;
    period_resolution[field] = serde_json::json!(normalize_rfc3339_utc(raw)?);
    Ok(())
}

/// Fonction validate_horoscope_period_request_scan_plan.
fn validate_horoscope_period_request_scan_plan(
    request: &HoroscopePeriodCalculationRequest,
) -> Result<(), String> {
    if request.scan_plan.snapshot_count != request.scan_plan.snapshots.len() as i32 {
        return Err("scan_plan.snapshot_count mismatch".to_string());
    }
    let start = request
        .period_resolution
        .get("start_datetime_utc")
        .and_then(|value| value.as_str())
        .ok_or_else(|| "missing period_resolution.start_datetime_utc".to_string())
        .and_then(parse_rfc3339)?;
    let end = request
        .period_resolution
        .get("end_datetime_utc")
        .and_then(|value| value.as_str())
        .ok_or_else(|| "missing period_resolution.end_datetime_utc".to_string())
        .and_then(parse_rfc3339)?;
    if end <= start {
        return Err("period end must be after start".to_string());
    }
    let mut keys = HashSet::new();
    for snapshot in &request.scan_plan.snapshots {
        if !keys.insert(snapshot.snapshot_key.as_str()) {
            return Err("scan_plan snapshot_key must be unique".to_string());
        }
        let reference = parse_rfc3339(&snapshot.reference_datetime_utc)?;
        if reference < start || reference >= end {
            return Err("scan_plan snapshot outside period".to_string());
        }
    }
    Ok(())
}
