//! Module astral_calculator\src\features\simplified\resolve.rs du moteur astral_calculator.

use chrono::{DateTime, Duration, NaiveDate, NaiveTime, TimeZone, Timelike, Utc};
use chrono_tz::Tz;

use super::catalog::SimplifiedCatalog;
use super::request::AstroSimplifiedNatalRequest;
use crate::shared::error::RuntimeError;

#[derive(Debug, Clone)]
/// Structure ResolvedSimplifiedInput.
pub struct ResolvedSimplifiedInput {
    pub input_precision_level: String,
    pub computed_scope: String,
    pub limitations: Vec<String>,
    pub excluded_features: Vec<String>,
    pub birth_date: NaiveDate,
    pub birth_time: Option<NaiveTime>,
    pub timezone: Option<Tz>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub house_system_code: String,
    pub zodiac_key: String,
}

pub const STABLE_SCOPE: &str = "stable_birth_date_profile";
pub const PLANETARY_SCOPE: &str = "planetary_positions";
pub const ANGULAR_SCOPE: &str = "angular_chart";

/// Fonction validate_and_resolve.
pub fn validate_and_resolve(
    request: &AstroSimplifiedNatalRequest,
    catalog: &SimplifiedCatalog,
) -> Result<ResolvedSimplifiedInput, RuntimeError> {
    crate::astrology::validation::validate_system_codes(
        &request.calculation.zodiacal_reference_system,
        "geocentric",
        &request.calculation.house_system,
    )?;
    if request.request_contract_version != super::request::SIMPLIFIED_REQUEST_CONTRACT_VERSION {
        return Err(RuntimeError::InvalidEngineRequest(format!(
            "unsupported request_contract_version: {}",
            request.request_contract_version
        )));
    }

    let birth_date = NaiveDate::parse_from_str(&request.birth.date, "%Y-%m-%d")
        .map_err(|_| RuntimeError::InvalidEngineRequest("birth.date must be YYYY-MM-DD".into()))?;

    if let Some(location) = &request.birth.location {
        crate::astrology::validation::validate_location(location.latitude, location.longitude)?;
    }

    let birth_time = match request.birth.time.as_deref() {
        Some(raw) => Some(parse_time(raw)?),
        None => None,
    };

    let timezone = match request.birth.timezone.as_deref() {
        Some(raw) => Some(parse_timezone(raw)?),
        None => {
            if birth_time.is_some() {
                return Err(RuntimeError::InvalidEngineRequest(
                    "birth.time requires birth.timezone".into(),
                ));
            }
            None
        }
    };

    let location_provided = request.birth.location.is_some();
    let time_provided = birth_time.is_some();
    let timezone_provided = timezone.is_some();

    let (latitude, longitude) = request
        .birth
        .location
        .as_ref()
        .map(|loc| (Some(loc.latitude), Some(loc.longitude)))
        .unwrap_or((None, None));

    let input_precision_level =
        classify_input_precision(location_provided, time_provided, timezone_provided);

    let computed_scope = match input_precision_level.as_str() {
        "datetime_without_location" => PLANETARY_SCOPE,
        "complete_birth_data" => ANGULAR_SCOPE,
        _ => STABLE_SCOPE,
    };

    let mut limitations = Vec::new();
    if !time_provided {
        limitations.push("birth_time_missing".to_string());
    }
    if location_provided && !timezone_provided && !time_provided {
        limitations.push("location_provided_without_usable_timezone".to_string());
    }
    if time_provided && timezone_provided && !location_provided {
        limitations.push("location_missing_for_ascendant_and_houses".to_string());
    }

    if catalog.input_precision(&input_precision_level).is_none() {
        return Err(RuntimeError::Ephemeris(format!(
            "unknown input_precision level in catalog: {input_precision_level}"
        )));
    }
    let Some(scope) = catalog.scope(computed_scope) else {
        return Err(RuntimeError::Ephemeris(format!(
            "unknown computed_scope in catalog: {computed_scope}"
        )));
    };
    let excluded_features = excluded_features_for_scope(scope);

    Ok(ResolvedSimplifiedInput {
        input_precision_level,
        computed_scope: computed_scope.to_string(),
        limitations,
        excluded_features,
        birth_date,
        birth_time,
        timezone,
        latitude,
        longitude,
        house_system_code: request.calculation.house_system.clone(),
        zodiac_key: request.calculation.zodiacal_reference_system.clone(),
    })
}

fn excluded_features_for_scope(scope: &crate::domain::CalculationScope) -> Vec<String> {
    let mut excluded_features = Vec::new();

    if !scope.supports_angles {
        excluded_features.push("ascendant".to_string());
        excluded_features.push("sect".to_string());
    }
    if !scope.supports_houses {
        excluded_features.push("houses".to_string());
        excluded_features.push("house_placements".to_string());
    }

    excluded_features
}

/// Fonction classify_input_precision.
fn classify_input_precision(
    location_provided: bool,
    time_provided: bool,
    timezone_provided: bool,
) -> String {
    match (time_provided, timezone_provided, location_provided) {
        (true, true, true) => "complete_birth_data".to_string(),
        (true, true, false) => "datetime_without_location".to_string(),
        (false, true, true) => "date_with_location_and_timezone_without_time".to_string(),
        (false, true, false) => "date_with_timezone_without_time".to_string(),
        (false, false, true) => "date_with_location_without_timezone".to_string(),
        (false, false, false) => "date_only".to_string(),
        (true, false, _) => "datetime_without_location".to_string(),
    }
}

/// Fonction parse_time.
fn parse_time(raw: &str) -> Result<NaiveTime, RuntimeError> {
    NaiveTime::parse_from_str(raw, "%H:%M:%S")
        .or_else(|_| NaiveTime::parse_from_str(raw, "%H:%M"))
        .map_err(|_| RuntimeError::InvalidEngineRequest("birth.time must be HH:MM:SS".into()))
        .and_then(|time| {
            if time.nanosecond() != 0 {
                Err(RuntimeError::InvalidEngineRequest(
                    "birth.time must use whole seconds".into(),
                ))
            } else {
                Ok(time)
            }
        })
}

/// Fonction parse_timezone.
fn parse_timezone(raw: &str) -> Result<Tz, RuntimeError> {
    raw.parse()
        .map_err(|_| RuntimeError::InvalidEngineRequest(format!("invalid timezone: {raw}")))
}

/// Fonction declared_datetime_utc.
pub fn declared_datetime_utc(
    resolved: &ResolvedSimplifiedInput,
) -> Result<Option<DateTime<Utc>>, RuntimeError> {
    let Some(time) = resolved.birth_time else {
        return Ok(None);
    };
    let Some(tz) = resolved.timezone else {
        return Err(RuntimeError::InvalidEngineRequest(
            "birth.time requires birth.timezone".into(),
        ));
    };
    let naive = resolved.birth_date.and_time(time);
    crate::shared::time::resolve_local(tz, naive, None)
        .ok_or_else(|| {
            RuntimeError::InvalidEngineRequest(
                "ambiguous or invalid local birth datetime for timezone".into(),
            )
        })
        .map(Some)
}

/// Fonction build_uncertainty_window.
pub fn build_uncertainty_window(
    resolved: &ResolvedSimplifiedInput,
    catalog: &SimplifiedCatalog,
) -> Result<(DateTime<Utc>, DateTime<Utc>), RuntimeError> {
    if let Some(instant) = declared_datetime_utc(resolved)? {
        return Ok((instant, instant));
    }

    if let Some(tz) = resolved.timezone {
        let (start, end) = crate::shared::time::civil_day_bounds(tz, resolved.birth_date)
            .ok_or_else(|| {
                RuntimeError::InvalidEngineRequest("nonexistent local civil date".into())
            })?;
        return Ok((start, end - Duration::seconds(1)));
    }

    if catalog.policy.date_only_uncertainty_mode != "world_civil_date_window" {
        return Err(RuntimeError::Ephemeris(format!(
            "unsupported date_only_uncertainty_mode: {}",
            catalog.policy.date_only_uncertainty_mode
        )));
    }

    let previous_day = resolved.birth_date - Duration::days(1);
    let next_day = resolved.birth_date + Duration::days(1);
    let start =
        Utc.from_utc_datetime(&previous_day.and_time(NaiveTime::from_hms_opt(10, 0, 0).unwrap()));
    let end = Utc.from_utc_datetime(&next_day.and_time(NaiveTime::from_hms_opt(12, 0, 0).unwrap()));
    Ok((start, end))
}

impl super::request::AstroSimplifiedNatalRequest {
    /// Resolve the prepared candidate on the whole-second UTC grid.
    pub fn resolve_candidate_window(
        prepared: &crate::application::chart_context::PreparedBirthCandidate,
    ) -> Result<crate::shared::time::UtcSecondWindow, RuntimeError> {
        crate::shared::time::resolve_prepared_window(
            prepared.precision.exact_utc,
            prepared.precision.civil_window.as_ref(),
            prepared.precision.timezone.as_deref(),
            &prepared.request.input.precision,
            prepared.profile.profile.max_civil_window_seconds,
        )
        .map_err(RuntimeError::InvalidEngineRequest)
    }
}
