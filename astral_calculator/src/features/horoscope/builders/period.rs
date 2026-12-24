use super::*;

/// Fonction build_horoscope_period_calculation_request_from_public.
pub async fn build_horoscope_period_calculation_request_from_public<R>(
    repository: &R,
    service_code: &str,
    payload: &Value,
) -> Result<HoroscopePeriodCalculationRequest, String>
where
    R: HoroscopeBuilderCatalog,
{
    validate_period_service_code(service_code)?;
    let request: PeriodPublicRequest =
        serde_json::from_value(payload.clone()).map_err(|err| err.to_string())?;
    let date = NaiveDate::parse_from_str(&request.anchor_date, "%Y-%m-%d")
        .map_err(|_| "HOROSCOPE_PERIOD_ANCHOR_DATE_REQUIRED".to_string())?;
    let tz = request
        .timezone
        .parse::<Tz>()
        .map_err(|_| "HOROSCOPE_PERIOD_TIMEZONE_REQUIRED".to_string())?;
    crate::shared::time::civil_day_bounds(tz, date)
        .ok_or_else(|| "HOROSCOPE_PERIOD_DATE_RANGE_MISMATCH".to_string())?;

    let profile = period_service_profile(repository, service_code).await?;
    let period_profile_code = profile
        .period_profile_code
        .ok_or_else(|| "HOROSCOPE_PERIOD_PROFILE_UNSUPPORTED".to_string())?;
    let scan_profile_code = profile
        .scan_profile_code
        .ok_or_else(|| "HOROSCOPE_PERIOD_SCAN_PLAN_INVALID".to_string())?;
    let period_resolution = resolve_period_window(
        repository,
        &period_profile_code,
        &request.anchor_date,
        &request.timezone,
    )
    .await?;
    let scan_profile = scan_profile(repository, &scan_profile_code).await?;
    let scan_plan = build_scan_plan(&period_resolution, &scan_profile_code, &scan_profile)?;
    validate_scan_plan_value(&period_resolution, &scan_plan, &scan_profile)?;

    let scan_plan: HoroscopeScanPlan =
        serde_json::from_value(scan_plan).map_err(|err| err.to_string())?;
    Ok(HoroscopePeriodCalculationRequest {
        contract_version: "horoscope_period_calculation_request".into(),
        service_code: service_code.to_string(),
        chart_calculation_id: request.chart_calculation_id,
        period_resolution,
        scan_plan,
    })
}

/// Fonction validate_period_service_code.
fn validate_period_service_code(service_code: &str) -> Result<(), String> {
    if matches!(
        service_code,
        HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE
            | HOROSCOPE_BASIC_NEXT_7_DAYS_NATAL_SERVICE_CODE
            | HOROSCOPE_PREMIUM_NEXT_7_DAYS_NATAL_SERVICE_CODE
    ) {
        Ok(())
    } else {
        Err("HOROSCOPE_SERVICE_NOT_IMPLEMENTED".to_string())
    }
}

/// Fonction resolve_period_window.
async fn resolve_period_window<R>(
    repository: &R,
    period_profile_code: &str,
    anchor_date: &str,
    timezone: &str,
) -> Result<Value, String>
where
    R: HoroscopeBuilderCatalog,
{
    let profiles = repository
        .astral_time_period_profiles()
        .await
        .map_err(|err| err.to_string())?;
    let profile_defs = profiles
        .into_iter()
        .map(map_period_profile_definition)
        .collect::<Result<Vec<_>, _>>()?;
    let resolver = astral_time_window::PeriodWindowResolver::new(profile_defs);
    let request = astral_time_window::PeriodWindowRequest {
        period_profile_code: period_profile_code.to_string(),
        anchor_date: anchor_date.to_string(),
        timezone: timezone.to_string(),
        custom_start_date: None,
        custom_end_date: None,
    };
    let resolved = resolver
        .resolve(&request)
        .map_err(map_period_window_error)?;
    let tz = timezone
        .parse::<Tz>()
        .map_err(|_| "HOROSCOPE_PERIOD_TIMEZONE_REQUIRED")?;
    let dates = resolved
        .included_dates()
        .iter()
        .map(|date| {
            NaiveDate::parse_from_str(date, "%Y-%m-%d")
                .map_err(|_| "HOROSCOPE_PERIOD_DATE_RANGE_MISMATCH")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let (start_utc, end_utc) = super::super::contracts::civil_date_envelope(tz, &dates)?;
    Ok(json!({
        "period_profile_code": period_profile_code,
        "anchor_date": anchor_date,
        "timezone": timezone,
        "start_datetime_local": start_utc.with_timezone(&tz).format("%Y-%m-%dT%H:%M:%S").to_string(),
        "end_datetime_local": end_utc.with_timezone(&tz).format("%Y-%m-%dT%H:%M:%S").to_string(),
        "start_datetime_utc": start_utc.to_rfc3339(),
        "end_datetime_utc": end_utc.to_rfc3339(),
        "end_exclusive": resolved.end_exclusive,
        "duration_days": resolved.duration_days,
        "included_dates": resolved.included_dates(),
        "included_days": resolved.included_days
    }))
}

/// Fonction map_period_window_error.
fn map_period_window_error(err: astral_time_window::PeriodWindowError) -> String {
    match err {
        astral_time_window::PeriodWindowError::InvalidTimezone(_) => {
            "HOROSCOPE_PERIOD_TIMEZONE_REQUIRED".to_string()
        }
        astral_time_window::PeriodWindowError::InvalidDate {
            field: "anchor_date",
            ..
        } => "HOROSCOPE_PERIOD_ANCHOR_DATE_REQUIRED".to_string(),
        astral_time_window::PeriodWindowError::InvalidDate { .. }
        | astral_time_window::PeriodWindowError::AmbiguousLocalDateTime { .. }
        | astral_time_window::PeriodWindowError::NonexistentLocalDateTime { .. } => {
            "HOROSCOPE_PERIOD_DATE_RANGE_MISMATCH".to_string()
        }
        _ => "HOROSCOPE_PERIOD_PROFILE_UNSUPPORTED".to_string(),
    }
}

/// Fonction build_scan_plan.
fn build_scan_plan(
    period_resolution: &Value,
    scan_profile_code: &str,
    scan_profile: &ScanProfile,
) -> Result<Value, String> {
    let tz = period_resolution["timezone"]
        .as_str()
        .ok_or_else(|| "HOROSCOPE_PERIOD_DATE_RANGE_MISMATCH".to_string())?
        .parse::<Tz>()
        .map_err(|_| "HOROSCOPE_PERIOD_TIMEZONE_REQUIRED".to_string())?;
    let dates = period_resolution["included_dates"]
        .as_array()
        .ok_or_else(|| "HOROSCOPE_PERIOD_DATE_RANGE_MISMATCH".to_string())?;
    let reference_times = scan_profile.reference_times()?;
    let mut snapshots = Vec::new();
    for value in dates {
        let date = value
            .as_str()
            .ok_or_else(|| "HOROSCOPE_PERIOD_DATE_RANGE_MISMATCH".to_string())?;
        let parsed = NaiveDate::parse_from_str(date, "%Y-%m-%d")
            .map_err(|_| "HOROSCOPE_PERIOD_DATE_RANGE_MISMATCH".to_string())?;
        for time in &reference_times {
            let local = parsed.and_time(*time);
            let utc = local_to_utc(tz, local, "HOROSCOPE_PERIOD_DATE_RANGE_MISMATCH")?;
            let time_label = time.format("%H:%M").to_string();
            let key = scan_key(date, *time, reference_times.len());
            snapshots.push(json!({
                "snapshot_key": key,
                "date": date,
                "reference_time_local": time_label,
                "reference_datetime_local": local.format("%Y-%m-%dT%H:%M:%S").to_string(),
                "reference_datetime_utc": utc
            }));
        }
    }
    let duration_days = period_resolution["duration_days"]
        .as_u64()
        .ok_or_else(|| "HOROSCOPE_PERIOD_DATE_RANGE_MISMATCH".to_string())?
        as usize;
    if snapshots.len() != duration_days * scan_profile.expected_snapshots_per_day {
        return Err("HOROSCOPE_PERIOD_SCAN_PLAN_INVALID".to_string());
    }
    Ok(json!({
        "scan_profile_code": scan_profile_code,
        "granularity": scan_profile.granularity,
        "snapshot_count": snapshots.len(),
        "snapshots": snapshots
    }))
}

/// Fonction validate_scan_plan_value.
fn validate_scan_plan_value(
    period_resolution: &Value,
    scan_plan: &Value,
    scan_profile: &ScanProfile,
) -> Result<(), String> {
    let start = period_resolution["start_datetime_utc"]
        .as_str()
        .ok_or_else(|| "HOROSCOPE_PERIOD_DATE_RANGE_MISMATCH".to_string())?;
    let end = period_resolution["end_datetime_utc"]
        .as_str()
        .ok_or_else(|| "HOROSCOPE_PERIOD_DATE_RANGE_MISMATCH".to_string())?;
    let start = chrono::DateTime::parse_from_rfc3339(start)
        .map_err(|_| "HOROSCOPE_PERIOD_DATE_RANGE_MISMATCH".to_string())?;
    let end = chrono::DateTime::parse_from_rfc3339(end)
        .map_err(|_| "HOROSCOPE_PERIOD_DATE_RANGE_MISMATCH".to_string())?;
    require_canonical_utc_offset(
        period_resolution["start_datetime_utc"]
            .as_str()
            .unwrap_or(""),
        "HOROSCOPE_PERIOD_DATE_RANGE_MISMATCH",
    )?;
    require_canonical_utc_offset(
        period_resolution["end_datetime_utc"].as_str().unwrap_or(""),
        "HOROSCOPE_PERIOD_DATE_RANGE_MISMATCH",
    )?;
    let included = period_resolution["included_dates"]
        .as_array()
        .ok_or_else(|| "HOROSCOPE_PERIOD_DATE_RANGE_MISMATCH".to_string())?;
    let snapshots = scan_plan["snapshots"]
        .as_array()
        .ok_or_else(|| "HOROSCOPE_PERIOD_SCAN_PLAN_INVALID".to_string())?;
    if scan_plan["snapshot_count"].as_u64() != Some(snapshots.len() as u64) {
        return Err("HOROSCOPE_PERIOD_SCAN_PLAN_INVALID".to_string());
    }
    if snapshots.len() != included.len() * scan_profile.expected_snapshots_per_day {
        return Err("HOROSCOPE_PERIOD_SCAN_PLAN_INVALID".to_string());
    }
    let mut keys = HashSet::new();
    let mut dates = HashSet::new();
    for snapshot in snapshots {
        let key = snapshot["snapshot_key"]
            .as_str()
            .ok_or_else(|| "HOROSCOPE_PERIOD_SCAN_PLAN_INVALID".to_string())?;
        if !keys.insert(key.to_string()) {
            return Err("HOROSCOPE_PERIOD_SCAN_PLAN_INVALID".to_string());
        }
        let date = snapshot["date"]
            .as_str()
            .ok_or_else(|| "HOROSCOPE_PERIOD_SCAN_PLAN_INVALID".to_string())?;
        dates.insert(date.to_string());
        let utc = snapshot["reference_datetime_utc"]
            .as_str()
            .ok_or_else(|| "HOROSCOPE_PERIOD_SCAN_PLAN_INVALID".to_string())?;
        require_canonical_utc_offset(utc, "HOROSCOPE_PERIOD_DATE_RANGE_MISMATCH")?;
        let utc = chrono::DateTime::parse_from_rfc3339(utc)
            .map_err(|_| "HOROSCOPE_PERIOD_SCAN_PLAN_INVALID".to_string())?;
        if utc < start || utc >= end {
            return Err("HOROSCOPE_PERIOD_SCAN_PLAN_INVALID".to_string());
        }
    }
    for date in included.iter().filter_map(Value::as_str) {
        if !dates.contains(date) {
            return Err("HOROSCOPE_PERIOD_SCAN_PLAN_INVALID".to_string());
        }
    }
    Ok(())
}

/// Fonction scan_profile.
async fn scan_profile<R>(repository: &R, scan_profile_code: &str) -> Result<ScanProfile, String>
where
    R: HoroscopeBuilderCatalog,
{
    let row = repository
        .horoscope_scan_profiles()
        .await
        .map_err(|err| err.to_string())?
        .into_iter()
        .find(|row| row.scan_profile_code == scan_profile_code && row.is_enabled)
        .ok_or_else(|| "HOROSCOPE_PERIOD_SCAN_PLAN_INVALID".to_string())?;
    Ok(ScanProfile {
        granularity: row.granularity,
        reference_time_local: row.reference_time_local,
        expected_snapshots_per_day: row.expected_snapshots_per_day as usize,
    })
}

fn map_period_profile_definition(
    row: HoroscopePeriodProfile,
) -> Result<astral_time_window::PeriodProfileDefinition, String> {
    Ok(astral_time_window::PeriodProfileDefinition {
        period_profile_code: row.period_profile_code,
        resolution_strategy: row.resolution_strategy,
        duration_days: row.duration_days.map(i64::from),
        week_offset: row.week_offset.map(i64::from),
        included_days: row.included_days.unwrap_or_default(),
        is_enabled: row.is_enabled,
    })
}

impl ScanProfile {
    /// Fonction reference_times.
    fn reference_times(&self) -> Result<Vec<NaiveTime>, String> {
        let times = self
            .reference_time_local
            .split(',')
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| {
                NaiveTime::parse_from_str(value, "%H:%M")
                    .map_err(|_| "HOROSCOPE_PERIOD_SCAN_PLAN_INVALID".to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;
        if times.len() != self.expected_snapshots_per_day || times.is_empty() {
            return Err("HOROSCOPE_PERIOD_SCAN_PLAN_INVALID".to_string());
        }
        Ok(times)
    }
}
