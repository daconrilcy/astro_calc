//! Module astral_calculator\src\features\horoscope\contracts.rs du moteur astral_calculator.

use serde::{Deserialize, Serialize};

pub use crate::domain::{HoroscopeSignalThemeMapping, HoroscopeSupportedObject};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
/// Structure HoroscopeCalculationRequest.
pub struct HoroscopeCalculationRequest {
    pub contract_version: String,
    pub service_code: String,
    pub period: HoroscopePeriod,
    pub chart_calculation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<HoroscopeLocation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot_profile_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub house_system_code: Option<String>,
    #[serde(default)]
    pub calculation_features: Vec<String>,
    pub slots: Vec<HoroscopeCalculationSlotRequest>,
}

impl HoroscopeCalculationRequest {
    pub async fn prepare_candidate<R, C>(
        repository: &R,
        charts: &C,
        request: &crate::domain::CandidateRequest<Self>,
    ) -> Result<
        crate::application::chart_context::PreparedLinkedCandidate<Self>,
        crate::shared::error::RuntimeError,
    >
    where
        R: crate::application::ports::CalculationProfileReader + ?Sized,
        C: crate::application::chart_context::CandidateChartReader + ?Sized,
    {
        let invalid = || {
            crate::shared::error::RuntimeError::InvalidEngineRequest(
                "invalid candidate horoscope date, timezone or location".into(),
            )
        };
        let period = &request.input.period;
        let date =
            chrono::NaiveDate::parse_from_str(&period.date, "%Y-%m-%d").map_err(|_| invalid())?;
        let tz = period
            .timezone
            .parse::<chrono_tz::Tz>()
            .map_err(|_| invalid())?;
        crate::shared::time::civil_day_bounds(tz, date).ok_or_else(invalid)?;
        if let Some(house) = &request.input.house_system_code {
            crate::astrology::validation::validate_system_codes("tropical", "geocentric", house)?;
        }
        if let Some(location) = &request.input.location {
            crate::astrology::validation::validate_location(location.latitude, location.longitude)?;
        }
        for slot in &request.input.slots {
            let time = chrono::NaiveTime::parse_from_str(&slot.reference_local_time, "%H:%M:%S")
                .or_else(|_| chrono::NaiveTime::parse_from_str(&slot.reference_local_time, "%H:%M"))
                .map_err(|_| invalid())?;
            crate::shared::time::resolve_local(tz, date.and_time(time), None)
                .ok_or_else(invalid)?;
        }
        let id = request
            .input
            .chart_calculation_id
            .parse::<i32>()
            .map_err(|_| {
                crate::shared::error::RuntimeError::InvalidEngineRequest(
                    "invalid linked chart id".into(),
                )
            })?;
        crate::application::chart_context::prepare_linked_candidate(repository, charts, request, id)
            .await
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
/// Structure HoroscopeLocation.
pub struct HoroscopeLocation {
    pub latitude: f64,
    pub longitude: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
/// Structure HoroscopePeriod.
pub struct HoroscopePeriod {
    pub date: String,
    pub timezone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
/// Structure HoroscopeCalculationSlotRequest.
pub struct HoroscopeCalculationSlotRequest {
    pub slot_code: String,
    pub start_local_time: String,
    pub end_local_time: String,
    pub reference_local_time: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
/// Structure HoroscopeCalculationResponse.
pub struct HoroscopeCalculationResponse {
    pub contract_version: String,
    pub service_code: String,
    pub period: HoroscopePeriod,
    pub slots: Vec<HoroscopeCalculationSlot>,
    pub calculation_warnings: Vec<String>,
    pub evidence_keys: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
/// Structure HoroscopeCalculationSlot.
pub struct HoroscopeCalculationSlot {
    pub slot_code: String,
    pub reference_local_time: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_datetime_utc: Option<String>,
    pub sky_snapshot: serde_json::Value,
    pub moon_context: serde_json::Value,
    pub transits_to_natal: Vec<HoroscopeTransitFact>,
    pub current_sky_aspects: Vec<serde_json::Value>,
    pub natal_house_activations: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_chart: Option<serde_json::Value>,
    #[serde(default)]
    pub local_house_placements: Vec<serde_json::Value>,
    #[serde(default)]
    pub angle_activations: Vec<serde_json::Value>,
    #[serde(default)]
    pub calculation_warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
/// Structure HoroscopeTransitFact.
pub struct HoroscopeTransitFact {
    pub evidence_key: String,
    pub fact_type: String,
    pub source: String,
    pub transiting_object: String,
    pub natal_target: Option<String>,
    pub aspect: Option<String>,
    pub orb_deg: Option<f64>,
    pub natal_house: Option<i32>,
}

/// A transit position in the fixed natal coordinate partition.
#[derive(Debug, Clone, Serialize)]
pub struct HoroscopeTransitPosition {
    pub position: crate::domain::ObjectPositionFact,
    pub natal_house_number: i32,
}

/// An identified relationship, with the rule that admitted it.
#[derive(Debug, Clone, Serialize)]
pub struct HoroscopeAspectView {
    pub source_id: i32,
    pub target_id: i32,
    pub aspect_id: i32,
    pub orb_deg: f64,
    pub phase: String,
    pub limit_deg: f64,
    pub rule_id: Option<i32>,
    pub fallback_definition_id: Option<i32>,
    pub reference_version_id: i32,
    pub profile_id: i32,
    pub rule_reason: String,
}

impl From<crate::astrology::aspects::ProfiledAspectMatch> for HoroscopeAspectView {
    fn from(value: crate::astrology::aspects::ProfiledAspectMatch) -> Self {
        Self {
            source_id: value.source_id,
            target_id: value.target_id,
            aspect_id: value.aspect_id,
            orb_deg: value.measurement.orb_deg,
            phase: value.measurement.phase.code().into(),
            limit_deg: value.orb.limit_deg,
            rule_id: value.orb.selected_rule_id,
            fallback_definition_id: value.orb.fallback_definition_id,
            reference_version_id: value.orb.reference_version_id,
            profile_id: value.orb.profile_id,
            rule_reason: match value.orb.reason {
                crate::astrology::profile::OrbReason::RankedRule => "ranked_rule",
                crate::astrology::profile::OrbReason::NatalDefinitionFallback => {
                    "natal_definition_fallback"
                }
            }
            .into(),
        }
    }
}

/// Complete facts for one civil slot, prior to reading selection.
#[derive(Debug, Clone, Serialize)]
pub struct HoroscopeInstantFacts {
    pub key: String,
    pub date: chrono::NaiveDate,
    pub instant_utc: chrono::DateTime<chrono::Utc>,
    pub positions: Vec<HoroscopeTransitPosition>,
    pub natal_targets: Vec<HoroscopeTransitPosition>,
    pub sky_aspects: Vec<HoroscopeAspectView>,
    pub natal_transits: Vec<HoroscopeAspectView>,
    pub local_chart: Option<serde_json::Value>,
    pub local_house_placements: Vec<serde_json::Value>,
    pub angle_activations: Vec<serde_json::Value>,
}

/// Indexed by civil date, UTC instant and slot key.
#[derive(Debug, Clone, Serialize)]
pub struct HoroscopeFactsView {
    pub astrology_profile: String,
    pub profile_id: i32,
    pub reference_version_id: i32,
    pub aspect_codes: std::collections::BTreeMap<i32, String>,
    #[serde(skip)]
    pub(super) request_identity: serde_json::Value,
    #[serde(skip)]
    pub(super) theme_mappings: Vec<HoroscopeSignalThemeMapping>,
    pub days: std::collections::BTreeMap<
        chrono::NaiveDate,
        std::collections::BTreeMap<
            chrono::DateTime<chrono::Utc>,
            std::collections::BTreeMap<String, HoroscopeInstantFacts>,
        >,
    >,
}

impl HoroscopeFactsView {
    pub fn instant(&self, instant: &HoroscopeInstant) -> Option<&HoroscopeInstantFacts> {
        self.days
            .get(&instant.date())?
            .get(&instant.utc())?
            .get(instant.key())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
/// Structure HoroscopePeriodCalculationRequest.
pub struct HoroscopePeriodCalculationRequest {
    pub contract_version: String,
    pub service_code: String,
    pub chart_calculation_id: String,
    pub period_resolution: serde_json::Value,
    pub scan_plan: HoroscopeScanPlan,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
/// Structure HoroscopeScanPlan.
pub struct HoroscopeScanPlan {
    pub scan_profile_code: String,
    pub granularity: String,
    pub snapshot_count: i32,
    pub snapshots: Vec<HoroscopeSnapshotRequest>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
/// Structure HoroscopeSnapshotRequest.
pub struct HoroscopeSnapshotRequest {
    pub snapshot_key: String,
    pub date: String,
    pub reference_time_local: String,
    pub reference_datetime_local: String,
    pub reference_datetime_utc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
/// Structure HoroscopePeriodCalculationResponse.
pub struct HoroscopePeriodCalculationResponse {
    pub contract_version: String,
    pub service_code: String,
    pub period_resolution: serde_json::Value,
    pub scan_plan: HoroscopeScanPlan,
    pub snapshots: Vec<HoroscopePeriodSnapshot>,
    pub calculation_warnings: Vec<String>,
    pub evidence_keys: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
/// Structure HoroscopePeriodSnapshot.
pub struct HoroscopePeriodSnapshot {
    pub snapshot_key: String,
    pub date: String,
    pub reference_datetime_utc: String,
    pub sky_snapshot: serde_json::Value,
    pub moon_context: serde_json::Value,
    pub transits_to_natal: Vec<HoroscopeTransitFact>,
    pub current_sky_aspects: Vec<serde_json::Value>,
    pub natal_house_activations: Vec<serde_json::Value>,
    #[serde(default)]
    pub calculation_warnings: Vec<String>,
}

/// A validated civil reference and its unique UTC identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoroscopeInstant {
    key: String,
    date: chrono::NaiveDate,
    local: chrono::DateTime<chrono::FixedOffset>,
    utc: chrono::DateTime<chrono::Utc>,
}

impl HoroscopeInstant {
    pub fn key(&self) -> &str {
        &self.key
    }
    pub fn date(&self) -> chrono::NaiveDate {
        self.date
    }
    pub fn local(&self) -> chrono::DateTime<chrono::FixedOffset> {
        self.local
    }
    pub fn utc(&self) -> chrono::DateTime<chrono::Utc> {
        self.utc
    }
}

/// A chronological plan. Keys and UTC instants are unique within the plan.
#[derive(Debug, Clone)]
pub struct HoroscopeInstantPlan {
    timezone: chrono_tz::Tz,
    instants: Vec<HoroscopeInstant>,
}

impl HoroscopeInstantPlan {
    pub fn timezone(&self) -> chrono_tz::Tz {
        self.timezone
    }
    pub fn instants(&self) -> &[HoroscopeInstant] {
        &self.instants
    }

    pub fn daily(
        request: &HoroscopeCalculationRequest,
        offsets: &std::collections::HashMap<String, i32>,
    ) -> Result<Self, String> {
        let date = parse_plan_date(&request.period.date)?;
        let timezone = parse_plan_zone(&request.period.timezone)?;
        let mut instants = Vec::new();
        for slot in &request.slots {
            validate_slot_range(slot)?;
            let time = parse_plan_time(&slot.reference_local_time)?;
            let utc = crate::shared::time::resolve_local(
                timezone,
                date.and_time(time),
                offsets.get(&slot.slot_code).copied(),
            )
            .ok_or("HOROSCOPE_SLOT_TIME_INVALID")?;
            instants.push(HoroscopeInstant {
                key: slot.slot_code.clone(),
                date,
                local: utc.with_timezone(&timezone).fixed_offset(),
                utc,
            });
        }
        if offsets
            .keys()
            .any(|key| !request.slots.iter().any(|s| &s.slot_code == key))
        {
            return Err("HOROSCOPE_SLOT_OFFSET_UNKNOWN".into());
        }
        Self::finish(timezone, instants)
    }

    pub fn period(request: &HoroscopePeriodCalculationRequest) -> Result<Self, String> {
        let invalid = "HOROSCOPE_PERIOD_SCAN_PLAN_INVALID";
        let zone = request.period_resolution["timezone"]
            .as_str()
            .ok_or(invalid)?;
        let timezone = parse_plan_zone(zone)?;
        let dates = request.period_resolution["included_dates"]
            .as_array()
            .ok_or(invalid)?;
        let mut included = std::collections::HashSet::new();
        for date in dates {
            if !included.insert(parse_plan_date(date.as_str().ok_or(invalid)?)?) {
                return Err(invalid.into());
            }
        }
        let start = parse_plan_utc(
            request.period_resolution["start_datetime_utc"]
                .as_str()
                .ok_or(invalid)?,
        )?;
        let end = parse_plan_utc(
            request.period_resolution["end_datetime_utc"]
                .as_str()
                .ok_or(invalid)?,
        )?;
        validate_period_bounds(&request.period_resolution, timezone, start, end)?;
        if request.scan_plan.snapshot_count < 0
            || request.scan_plan.snapshot_count as usize != request.scan_plan.snapshots.len()
        {
            return Err(invalid.into());
        }
        let mut instants = Vec::new();
        for snapshot in &request.scan_plan.snapshots {
            let instant = snapshot_instant(snapshot, timezone)?;
            if !included.contains(&instant.date) || instant.utc < start || instant.utc >= end {
                return Err(invalid.into());
            }
            instants.push(instant);
        }
        if included
            .iter()
            .any(|date| !instants.iter().any(|i| &i.date == date))
        {
            return Err(invalid.into());
        }
        Self::finish(timezone, instants)
    }

    fn finish(
        timezone: chrono_tz::Tz,
        mut instants: Vec<HoroscopeInstant>,
    ) -> Result<Self, String> {
        let mut keys = std::collections::HashSet::new();
        let mut utc = std::collections::HashSet::new();
        if instants.is_empty()
            || instants.iter().any(|i| {
                i.key.trim().is_empty() || !keys.insert(i.key.clone()) || !utc.insert(i.utc)
            })
        {
            return Err("HOROSCOPE_INSTANT_COLLISION".into());
        }
        instants.sort_by_key(|i| i.utc);
        Ok(Self { timezone, instants })
    }
}

fn parse_plan_date(raw: &str) -> Result<chrono::NaiveDate, String> {
    let date =
        chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d").map_err(|_| "HOROSCOPE_DATE_INVALID")?;
    if date.format("%Y-%m-%d").to_string() != raw {
        return Err("HOROSCOPE_DATE_INVALID".into());
    }
    Ok(date)
}

fn parse_plan_zone(raw: &str) -> Result<chrono_tz::Tz, String> {
    raw.parse().map_err(|_| "HOROSCOPE_TIMEZONE_INVALID".into())
}

fn parse_plan_time(raw: &str) -> Result<chrono::NaiveTime, String> {
    use chrono::Timelike;
    let time = chrono::NaiveTime::parse_from_str(raw, "%H:%M")
        .or_else(|_| chrono::NaiveTime::parse_from_str(raw, "%H:%M:%S"))
        .map_err(|_| "HOROSCOPE_SLOT_TIME_INVALID")?;
    if time.nanosecond() != 0 {
        return Err("HOROSCOPE_SLOT_TIME_INVALID".into());
    }
    Ok(time)
}

fn validate_slot_range(slot: &HoroscopeCalculationSlotRequest) -> Result<(), String> {
    let start = parse_plan_time(&slot.start_local_time)?;
    let end = parse_plan_time(&slot.end_local_time)?;
    let reference = parse_plan_time(&slot.reference_local_time)?;
    let inside = if start < end {
        start <= reference && reference < end
    } else {
        start > end && (reference >= start || reference < end)
    };
    if !inside || slot.slot_code.trim().is_empty() {
        return Err("HOROSCOPE_SLOT_RANGE_INVALID".into());
    }
    Ok(())
}

fn parse_plan_utc(raw: &str) -> Result<chrono::DateTime<chrono::Utc>, String> {
    crate::shared::time::require_canonical_utc_offset(raw, "HOROSCOPE_UTC_INVALID")?;
    let dt = chrono::DateTime::parse_from_rfc3339(raw).map_err(|_| "HOROSCOPE_UTC_INVALID")?;
    if dt.timestamp_subsec_nanos() != 0 {
        return Err("HOROSCOPE_UTC_INVALID".into());
    }
    Ok(dt.with_timezone(&chrono::Utc))
}

/// UTC envelope of civil dates, including disjoint days.
pub(super) fn civil_date_envelope(
    zone: chrono_tz::Tz,
    dates: &[chrono::NaiveDate],
) -> Result<(chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>), String> {
    let invalid = "HOROSCOPE_PERIOD_DATE_RANGE_MISMATCH";
    let first = *dates.iter().min().ok_or(invalid)?;
    let last = *dates.iter().max().ok_or(invalid)?;
    for date in dates
        .iter()
        .filter(|date| **date != first && **date != last)
    {
        crate::shared::time::civil_day_bounds(zone, *date).ok_or(invalid)?;
    }
    let boundary_window = |date: chrono::NaiveDate| {
        let start = date.and_hms_opt(0, 0, 0).ok_or(invalid)?;
        let end = date
            .succ_opt()
            .and_then(|next| next.and_hms_opt(0, 0, 0))
            .ok_or(invalid)?;
        crate::shared::time::resolve_civil_window(
            start,
            end,
            Some(zone),
            crate::shared::time::WindowBoundaryReason::CivilDayStart,
            86400,
        )
        .map_err(|_| invalid.to_string())
    };
    let first_window = boundary_window(first)?;
    let start = first_window.segments().first().ok_or(invalid)?.start;
    if first == last {
        return Ok((start, first_window.segments().last().ok_or(invalid)?.end));
    }
    let last_window = boundary_window(last)?;
    Ok((start, last_window.segments().last().ok_or(invalid)?.end))
}

fn validate_period_bounds(
    resolution: &serde_json::Value,
    zone: chrono_tz::Tz,
    start: chrono::DateTime<chrono::Utc>,
    end: chrono::DateTime<chrono::Utc>,
) -> Result<(), String> {
    let invalid = "HOROSCOPE_PERIOD_DATE_RANGE_MISMATCH";
    let local = |key: &str| {
        chrono::NaiveDateTime::parse_from_str(
            resolution[key].as_str().ok_or(invalid)?,
            "%Y-%m-%dT%H:%M:%S",
        )
        .map_err(|_| invalid)
    };
    let dates = resolution["included_dates"].as_array().ok_or(invalid)?;
    let dates = dates
        .iter()
        .map(|date| parse_plan_date(date.as_str().ok_or(invalid)?))
        .collect::<Result<Vec<_>, _>>()?;
    let (first_start, last_end) = civil_date_envelope(zone, &dates)?;
    if start != first_start
        || end != last_end
        || start >= end
        || resolution["end_exclusive"].as_bool() != Some(true)
        || start.with_timezone(&zone).naive_local() != local("start_datetime_local")?
        || end.with_timezone(&zone).naive_local() != local("end_datetime_local")?
    {
        return Err(invalid.into());
    }
    Ok(())
}

fn snapshot_instant(
    snapshot: &HoroscopeSnapshotRequest,
    zone: chrono_tz::Tz,
) -> Result<HoroscopeInstant, String> {
    let invalid = "HOROSCOPE_PERIOD_SCAN_PLAN_INVALID";
    let date = parse_plan_date(&snapshot.date)?;
    let utc = parse_plan_utc(&snapshot.reference_datetime_utc)?;
    let explicit = chrono::DateTime::parse_from_rfc3339(&snapshot.reference_datetime_local).ok();
    let civil = explicit
        .map(|dt| dt.naive_local())
        .or_else(|| {
            chrono::NaiveDateTime::parse_from_str(
                &snapshot.reference_datetime_local,
                "%Y-%m-%dT%H:%M:%S",
            )
            .ok()
        })
        .ok_or(invalid)?;
    let offset = explicit.map(|dt| dt.offset().local_minus_utc());
    let resolved = crate::shared::time::resolve_local(zone, civil, offset).ok_or(invalid)?;
    if resolved != utc
        || civil.date() != date
        || civil.time() != parse_plan_time(&snapshot.reference_time_local)?
    {
        return Err(invalid.into());
    }
    let local = utc.with_timezone(&zone);
    Ok(HoroscopeInstant {
        key: snapshot.snapshot_key.clone(),
        date,
        local: local.fixed_offset(),
        utc,
    })
}
