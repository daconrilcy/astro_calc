//! Module astral_calculator\src\features\horoscope\builders.rs du moteur astral_calculator.

use std::collections::HashSet;

use crate::application::ports::{HoroscopeBuilderCatalog, HoroscopePeriodProfile};
use crate::shared::time::{local_to_utc, require_canonical_utc_offset};
use chrono::{NaiveDate, NaiveTime};
use chrono_tz::Tz;
use serde::Deserialize;
use serde_json::{json, Value};

use super::{
    HoroscopeCalculationRequest, HoroscopeCalculationSlotRequest, HoroscopeLocation,
    HoroscopePeriod, HoroscopePeriodCalculationRequest, HoroscopeScanPlan,
    HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE, HOROSCOPE_BASIC_NEXT_7_DAYS_NATAL_SERVICE_CODE,
    HOROSCOPE_FREE_DAILY_SERVICE_CODE, HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE,
    HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE,
    HOROSCOPE_PREMIUM_NEXT_7_DAYS_NATAL_SERVICE_CODE,
};

#[derive(Debug, Clone, Deserialize)]
/// Structure DailyPublicRequest.
struct DailyPublicRequest {
    date: String,
    timezone: String,
    chart_calculation_id: String,
    #[serde(default)]
    location: Option<HoroscopeLocation>,
}

#[derive(Debug, Clone, Deserialize)]
/// Structure PeriodPublicRequest.
struct PeriodPublicRequest {
    anchor_date: String,
    timezone: String,
    chart_calculation_id: String,
}

#[derive(Debug, Clone, Deserialize)]
/// Structure SlotProfileRow.
struct SlotProfileRow {
    slot_code: String,
    start_local_time: String,
    end_local_time: String,
    reference_local_time: String,
    sort_order: i32,
}

#[derive(Debug, Clone)]
/// Structure ServiceProfile.
struct ServiceProfile {
    time_slot_profile_code: Option<String>,
    house_system_code: Option<String>,
    period_profile_code: Option<String>,
    scan_profile_code: Option<String>,
}

#[derive(Debug, Clone)]
/// Structure ScanProfile.
struct ScanProfile {
    granularity: String,
    reference_time_local: String,
    expected_snapshots_per_day: usize,
}

mod daily;
mod period;

pub use daily::build_horoscope_daily_calculation_request_from_public;
pub use period::build_horoscope_period_calculation_request_from_public;

/// Fonction service_profile.
async fn service_profile<R>(repository: &R, service_code: &str) -> Result<ServiceProfile, String>
where
    R: HoroscopeBuilderCatalog,
{
    let row = repository
        .horoscope_service_profiles()
        .await
        .map_err(|err| err.to_string())?
        .into_iter()
        .find(|row| row.service_code == service_code)
        .ok_or_else(|| "HOROSCOPE_SERVICE_NOT_IMPLEMENTED".to_string())?;
    Ok(ServiceProfile {
        time_slot_profile_code: row.time_slot_profile_code,
        house_system_code: row.house_system_code,
        period_profile_code: row.period_profile_code,
        scan_profile_code: row.scan_profile_code,
    })
}

/// Fonction period_service_profile.
async fn period_service_profile<R>(
    repository: &R,
    service_code: &str,
) -> Result<ServiceProfile, String>
where
    R: HoroscopeBuilderCatalog,
{
    let profile = service_profile(repository, service_code).await?;
    if profile.period_profile_code.is_none() || profile.scan_profile_code.is_none() {
        return Err("HOROSCOPE_PERIOD_PROFILE_UNSUPPORTED".to_string());
    }
    Ok(profile)
}

use super::application::horoscope_service::{HoroscopeCandidateContext, HoroscopeInstantPlan};

impl<E> HoroscopeCandidateContext<E> {
    pub fn chart_id(&self) -> i32 {
        self.chart.id
    }
    pub fn chart(&self) -> &crate::application::ports::StoredCandidateChart {
        &self.chart
    }
    pub fn profile(&self) -> &crate::domain::CalculationProfileSnapshot {
        &self.profile
    }

    fn validate_chart_id(&self, raw: &str) -> Result<(), String> {
        if raw.parse::<i32>().ok() != Some(self.chart.id) {
            return Err("HOROSCOPE_CHART_ID_MISMATCH".into());
        }
        Ok(())
    }

    pub fn daily_plan(
        &self,
        request: &HoroscopeCalculationRequest,
        offsets: &std::collections::HashMap<String, i32>,
    ) -> Result<HoroscopeInstantPlan, String> {
        self.validate_chart_id(&request.chart_calculation_id)?;
        let service = unique_service(&self.service_profiles, &request.service_code)?;
        validate_slot_profile(
            service.time_slot_profile_code.as_deref(),
            request.slot_profile_code.as_deref(),
            request.service_code == HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE,
        )?;
        let rows: Vec<_> = self
            .slot_profiles
            .iter()
            .filter(|s| s.service_code == request.service_code)
            .collect();
        if rows.len() != request.slots.len() || rows.is_empty() {
            return Err("HOROSCOPE_SLOT_PROFILE_MISMATCH".into());
        }
        for slot in &request.slots {
            let matching: Vec<_> = rows
                .iter()
                .filter(|r| r.slot_code == slot.slot_code)
                .collect();
            if matching.len() != 1
                || matching[0].start_local_time != slot.start_local_time
                || matching[0].end_local_time != slot.end_local_time
                || matching[0].reference_local_time != slot.reference_local_time
            {
                return Err("HOROSCOPE_SLOT_PROFILE_MISMATCH".into());
            }
        }
        if request.service_code
            == crate::features::horoscope::HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE
        {
            let house = request
                .house_system_code
                .as_ref()
                .ok_or("HOROSCOPE_HOUSE_SYSTEM_REQUIRED")?;
            if request.location.is_none() || !self.local_house_systems.contains_key(house) {
                return Err("HOROSCOPE_LOCAL_CONTEXT_INVALID".into());
            }
            if let Some(location) = &request.location {
                crate::astrology::validation::validate_location(
                    location.latitude,
                    location.longitude,
                )
                .map_err(|e| e.to_string())?;
            }
        }
        HoroscopeInstantPlan::daily(request, offsets)
    }

    pub fn period_plan(
        &self,
        request: &HoroscopePeriodCalculationRequest,
    ) -> Result<HoroscopeInstantPlan, String> {
        self.validate_chart_id(&request.chart_calculation_id)?;
        let service = unique_service(&self.service_profiles, &request.service_code)?;
        if service.scan_profile_code.as_ref() != Some(&request.scan_plan.scan_profile_code)
            || service.period_profile_code.as_deref()
                != request.period_resolution["period_profile_code"].as_str()
        {
            return Err("HOROSCOPE_PERIOD_PROFILE_MISMATCH".into());
        }
        let scans: Vec<_> = self
            .scan_profiles
            .iter()
            .filter(|p| p.is_enabled && p.scan_profile_code == request.scan_plan.scan_profile_code)
            .collect();
        if scans.len() != 1 || scans[0].granularity != request.scan_plan.granularity {
            return Err("HOROSCOPE_PERIOD_SCAN_PLAN_INVALID".into());
        }
        let plan = HoroscopeInstantPlan::period(request)?;
        validate_scan_times(&plan, scans[0])?;
        self.validate_period_profile(request)?;
        Ok(plan)
    }

    fn validate_period_profile(
        &self,
        request: &HoroscopePeriodCalculationRequest,
    ) -> Result<(), String> {
        let invalid = "HOROSCOPE_PERIOD_PROFILE_MISMATCH";
        let code = request.period_resolution["period_profile_code"]
            .as_str()
            .ok_or(invalid)?;
        let anchor = request.period_resolution["anchor_date"]
            .as_str()
            .ok_or(invalid)?;
        let zone = request.period_resolution["timezone"]
            .as_str()
            .ok_or(invalid)?;
        let profiles: Vec<_> = self
            .period_profiles
            .iter()
            .map(|p| astral_time_window::PeriodProfileDefinition {
                period_profile_code: p.period_profile_code.clone(),
                resolution_strategy: p.resolution_strategy.clone(),
                duration_days: p.duration_days.map(i64::from),
                week_offset: p.week_offset.map(i64::from),
                included_days: p.included_days.clone().unwrap_or_default(),
                is_enabled: p.is_enabled,
            })
            .collect();
        let resolved = astral_time_window::PeriodWindowResolver::new(profiles)
            .resolve(&astral_time_window::PeriodWindowRequest {
                period_profile_code: code.into(),
                anchor_date: anchor.into(),
                timezone: zone.into(),
                custom_start_date: None,
                custom_end_date: None,
            })
            .map_err(|_| invalid)?;
        // The instant plan has already checked the civil envelope and local bounds.
        if request.period_resolution["end_exclusive"] != true
            || !same_dates(
                &request.period_resolution["included_dates"],
                &resolved.included_dates(),
            )
            || request.period_resolution["duration_days"] != resolved.duration_days
            || request.period_resolution["included_days"]
                != serde_json::json!(resolved.included_days)
        {
            return Err(invalid.into());
        }
        Ok(())
    }
}

fn unique_service<'a>(
    profiles: &'a [crate::application::ports::HoroscopeServiceProfile],
    code: &str,
) -> Result<&'a crate::application::ports::HoroscopeServiceProfile, String> {
    let mut matching = profiles.iter().filter(|p| p.service_code == code);
    let profile = matching.next().ok_or("HOROSCOPE_SERVICE_NOT_IMPLEMENTED")?;
    if matching.next().is_some() {
        return Err("HOROSCOPE_SERVICE_AMBIGUOUS".into());
    }
    Ok(profile)
}

fn validate_scan_times(
    plan: &HoroscopeInstantPlan,
    profile: &crate::application::ports::HoroscopeScanProfileDefinition,
) -> Result<(), String> {
    let invalid = "HOROSCOPE_PERIOD_SCAN_PLAN_INVALID";
    let times = profile
        .reference_time_local
        .split(',')
        .map(str::trim)
        .map(|s| chrono::NaiveTime::parse_from_str(s, "%H:%M").map_err(|_| invalid))
        .collect::<Result<std::collections::HashSet<_>, _>>()?;
    if times.len() != profile.expected_snapshots_per_day as usize || times.is_empty() {
        return Err(invalid.into());
    }
    let dates: HashSet<_> = plan.instants().iter().map(|i| i.date()).collect();
    if plan.instants().len() != dates.len() * times.len() {
        return Err(invalid.into());
    }
    for instant in plan.instants() {
        if instant.key()
            != scan_key(
                &instant.date().to_string(),
                instant.local().time(),
                times.len(),
            )
        {
            return Err(invalid.into());
        }
    }
    for date in dates {
        let actual: HashSet<_> = plan
            .instants()
            .iter()
            .filter(|i| i.date() == date)
            .map(|i| i.local().time())
            .collect();
        if actual != times {
            return Err(invalid.into());
        }
    }
    Ok(())
}

fn same_dates(actual: &Value, expected: &[String]) -> bool {
    let Some(actual) = actual.as_array() else {
        return false;
    };
    let dates: Option<HashSet<_>> = actual.iter().map(Value::as_str).collect();
    let Some(dates) = dates else {
        return false;
    };
    actual.len() == expected.len()
        && dates.len() == expected.len()
        && expected.iter().all(|date| dates.contains(date.as_str()))
}

fn scan_key(date: &str, time: NaiveTime, count_per_day: usize) -> String {
    let label = if count_per_day == 1 && time == NaiveTime::from_hms_opt(12, 0, 0).unwrap() {
        "noon".to_owned()
    } else {
        time.format("%H:%M").to_string()
    };
    format!("{date}:{label}")
}

fn validate_slot_profile(
    expected: Option<&str>,
    supplied: Option<&str>,
    required: bool,
) -> Result<(), String> {
    let invalid = "HOROSCOPE_SLOT_PROFILE_MISMATCH";
    let expected = expected
        .filter(|code| !code.trim().is_empty())
        .ok_or(invalid)?;
    if (required && supplied.is_none()) || supplied.is_some_and(|code| code != expected) {
        return Err(invalid.into());
    }
    Ok(())
}
