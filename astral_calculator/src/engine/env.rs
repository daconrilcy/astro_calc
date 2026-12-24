//! Module astral_calculator\src\engine\env.rs du moteur astral_calculator.

use chrono::{DateTime, Utc};

use crate::application::ports::ReferenceSystemCatalog;
use crate::domain::{
    AstrologyProfile, CandidateBirth, CandidateLocation, CandidateRequest, CandidateSelection,
    CandidateSystems, CivilInterval, CivilPrecision,
};
use crate::engine::{
    AstroEngineRequest, EngineBirthLocation, EngineBirthRequest, EngineCalculationRequest,
    EngineProjectionRequest, REQUEST_CONTRACT_VERSION,
};

pub use crate::engine::calculation_refs::{
    coordinate_reference_system_id_from_env, coordinate_reference_system_key_from_env,
    house_system_code_from_env, house_system_id_from_env, zodiacal_reference_system_id_from_env,
    zodiacal_reference_system_key_from_env,
};

/// Fonction birth_datetime_utc_from_env.
pub fn birth_datetime_utc_from_env() -> Result<DateTime<Utc>, Box<dyn std::error::Error>> {
    let date = optional_non_empty_env("ASTRAL_BIRTH_DATE");
    let time = optional_non_empty_env("ASTRAL_BIRTH_TIME");
    let timezone = optional_non_empty_env("ASTRAL_BIRTH_TIMEZONE");

    match (date, time, timezone) {
        (Some(date), Some(time), Some(timezone)) => {
            Ok(crate::engine::local_birth_to_utc(&date, &time, &timezone)?)
        }
        (None, None, None) => {
            let utc_raw = std::env::var("ASTRAL_BIRTH_DATETIME_UTC").map_err(|_| {
                "set ASTRAL_BIRTH_DATE, ASTRAL_BIRTH_TIME and ASTRAL_BIRTH_TIMEZONE together, or ASTRAL_BIRTH_DATETIME_UTC"
            })?;
            Ok(utc_raw.parse::<DateTime<Utc>>()?)
        }
        _ => Err(
            "ASTRAL_BIRTH_DATE, ASTRAL_BIRTH_TIME and ASTRAL_BIRTH_TIMEZONE must all be set together"
                .into(),
        ),
    }
}

const PROJECTION_LEVELS: &[&str] = &["compact", "standard", "rich", "expert"];

/// Fonction engine_request_from_env.
pub async fn engine_request_from_env<R>(
    repository: &R,
) -> Result<AstroEngineRequest, Box<dyn std::error::Error>>
where
    R: ReferenceSystemCatalog,
{
    let (date, time, timezone) = birth_fields_from_env()?;
    let projection_level = projection_level_from_env()?;

    Ok(AstroEngineRequest {
        request_contract_version: REQUEST_CONTRACT_VERSION.to_string(),
        request_id: optional_non_empty_env("ASTRAL_REQUEST_ID"),
        idempotency_key: optional_non_empty_env("ASTRAL_IDEMPOTENCY_KEY"),
        calculation: EngineCalculationRequest {
            calculation_type: "natal".to_string(),
            zodiacal_reference_system: zodiacal_reference_system_key_from_env(repository).await?,
            coordinate_reference_system: coordinate_reference_system_key_from_env(repository)
                .await?,
            house_system: house_system_code_from_env(repository).await?,
        },
        birth: EngineBirthRequest {
            date,
            time,
            timezone,
            location: EngineBirthLocation {
                label: optional_non_empty_env("ASTRAL_LOCATION_LABEL"),
                latitude: required_parse("ASTRAL_LATITUDE_DEG")?,
                longitude: required_parse("ASTRAL_LONGITUDE_DEG")?,
                country_code: optional_non_empty_env("ASTRAL_COUNTRY_CODE"),
            },
            time_precision: optional_non_empty_env("ASTRAL_TIME_PRECISION"),
        },
        projection: EngineProjectionRequest {
            contract_version: Some("llm_projection_natal_v1".to_string()),
            level: projection_level,
            language_code: optional_non_empty_env("ASTRAL_OUTPUT_LANGUAGE"),
        },
    })
}

/// Fonction projection_level_from_env.
fn projection_level_from_env() -> Result<String, Box<dyn std::error::Error>> {
    let level = std::env::var("ASTRAL_PROJECTION_LEVEL").unwrap_or_else(|_| "rich".to_string());
    let level = level.trim().to_string();
    if PROJECTION_LEVELS.contains(&level.as_str()) {
        Ok(level)
    } else {
        Err(format!(
            "ASTRAL_PROJECTION_LEVEL must be one of: {}",
            PROJECTION_LEVELS.join(", ")
        )
        .into())
    }
}

/// Fonction birth_fields_from_env.
fn birth_fields_from_env() -> Result<(String, String, String), Box<dyn std::error::Error>> {
    let date = std::env::var("ASTRAL_BIRTH_DATE").ok();
    let time = std::env::var("ASTRAL_BIRTH_TIME").ok();
    let timezone = std::env::var("ASTRAL_BIRTH_TIMEZONE").ok();

    match (date, time, timezone) {
        (Some(date), Some(time), Some(timezone)) => Ok((date, time, timezone)),
        (None, None, None) => {
            let utc_raw = std::env::var("ASTRAL_BIRTH_DATETIME_UTC").map_err(|_| {
                "set ASTRAL_BIRTH_DATE, ASTRAL_BIRTH_TIME and ASTRAL_BIRTH_TIMEZONE together, or ASTRAL_BIRTH_DATETIME_UTC"
            })?;
            let utc: DateTime<Utc> = utc_raw.parse()?;
            let timezone = std::env::var("ASTRAL_BIRTH_TIMEZONE")
                .unwrap_or_else(|_| "UTC".to_string());
            Ok((
                utc.format("%Y-%m-%d").to_string(),
                utc.format("%H:%M:%S").to_string(),
                timezone,
            ))
        }
        _ => Err(
            "ASTRAL_BIRTH_DATE, ASTRAL_BIRTH_TIME and ASTRAL_BIRTH_TIMEZONE must all be set together"
                .into(),
        ),
    }
}

/// Fonction optional_non_empty_env.
fn optional_non_empty_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// Fonction required_parse.
fn required_parse<T>(name: &str) -> Result<T, Box<dyn std::error::Error>>
where
    T: std::str::FromStr,
    T::Err: std::error::Error + 'static,
{
    std::env::var(name)?
        .parse::<T>()
        .map_err(|error| format!("{name} is invalid: {error}").into())
}

/// Le profil et la précision sont obligatoires pour les contrats candidats.
pub fn candidate_profile_from_env() -> Result<AstrologyProfile, &'static str> {
    match optional_non_empty_env("ASTRAL_ASTROLOGY_PROFILE").as_deref() {
        Some("traditional") => Ok(AstrologyProfile::Traditional),
        Some("modern") => Ok(AstrologyProfile::Modern),
        _ => Err("INVALID_PROFILE_SELECTION"),
    }
}

/// Construit la même entrée civile que l’adaptateur HTTP.
pub async fn candidate_request_from_env<R: ReferenceSystemCatalog>(
    repository: &R,
    profile: AstrologyProfile,
    published_version: i32,
) -> Result<CandidateRequest<CandidateBirth>, &'static str> {
    if optional_non_empty_env("ASTRAL_CALCULATION_PROFILE_ID").is_some() {
        return Err("INVALID_PROFILE_SELECTION");
    }
    if let Some(value) = optional_non_empty_env("ASTRAL_REFERENCE_VERSION_ID") {
        if value.parse::<i32>().ok() != Some(published_version) {
            return Err("INVALID_PROFILE_SELECTION");
        }
    }
    let systems = candidate_systems(repository).await?;
    let location = match (
        optional_non_empty_env("ASTRAL_LATITUDE_DEG"),
        optional_non_empty_env("ASTRAL_LONGITUDE_DEG"),
    ) {
        (Some(lat), Some(lon)) => Some(CandidateLocation {
            latitude_deg: lat.parse().map_err(|_| "INVALID_LOCATION")?,
            longitude_deg: lon.parse().map_err(|_| "INVALID_LOCATION")?,
        }),
        (None, None) => None,
        _ => return Err("INVALID_LOCATION"),
    };
    let date = candidate_required("ASTRAL_BIRTH_DATE", "INVALID_CIVIL_TIME")?;
    let precision = candidate_precision()?;
    Ok(CandidateRequest {
        subject_label: optional_non_empty_env("ASTRAL_SUBJECT_LABEL"),
        selection: CandidateSelection {
            astrology_profile: profile,
            reference_version_id: published_version,
            interpretation_profile_code: None,
            predictive_profile_code: None,
        },
        input: CandidateBirth {
            date,
            precision,
            location,
            systems,
        },
    })
}

async fn candidate_systems<R: ReferenceSystemCatalog>(
    repository: &R,
) -> Result<CandidateSystems, &'static str> {
    let zodiac = repository
        .zodiacal_reference_systems()
        .await
        .map_err(|e| e.diagnostic().0)?;
    let coordinate = repository
        .coordinate_reference_systems()
        .await
        .map_err(|e| e.diagnostic().0)?;
    let houses = repository
        .house_systems()
        .await
        .map_err(|e| e.diagnostic().0)?;
    Ok(CandidateSystems {
        zodiacal_reference_system: candidate_system_key(
            zodiac.into_iter().map(|r| (r.id, r.key)),
            "ASTRAL_ZODIACAL_REFERENCE_SYSTEM",
            "ASTRAL_ZODIACAL_REFERENCE_SYSTEM_ID",
            "tropical",
        )?,
        coordinate_reference_system: candidate_system_key(
            coordinate.into_iter().map(|r| (r.id, r.key)),
            "ASTRAL_COORDINATE_REFERENCE_SYSTEM",
            "ASTRAL_COORDINATE_REFERENCE_SYSTEM_ID",
            "geocentric",
        )?,
        house_system: candidate_system_key(
            houses.into_iter().map(|r| (r.id, r.code)),
            "ASTRAL_HOUSE_SYSTEM",
            "ASTRAL_HOUSE_SYSTEM_ID",
            "placidus",
        )?,
    })
}

fn candidate_system_key(
    rows: impl Iterator<Item = (i32, String)>,
    key_variable: &str,
    id_variable: &str,
    default_key: &str,
) -> Result<String, &'static str> {
    const INVALID: &str = "UNSUPPORTED_REFERENCE_SYSTEM";
    let rows: Vec<_> = rows.collect();
    let key = optional_non_empty_env(key_variable);
    let id = optional_non_empty_env(id_variable)
        .map(|value| value.parse::<i32>().map_err(|_| INVALID))
        .transpose()?;
    let mut matching = rows.iter().filter(|(row_id, row_key)| {
        key.as_ref().is_none_or(|key| row_key == key)
            && id.is_none_or(|id| *row_id == id)
            && (key.is_some() || id.is_some() || row_key == default_key)
    });
    let selected = matching.next().ok_or(INVALID)?;
    if matching.next().is_some() {
        return Err(INVALID);
    }
    Ok(selected.1.clone())
}

fn candidate_precision() -> Result<CivilPrecision, &'static str> {
    let zone = optional_non_empty_env("ASTRAL_BIRTH_TIMEZONE");
    let offset = optional_non_empty_env("ASTRAL_UTC_OFFSET_SECONDS")
        .map(|value| value.parse::<i32>().map_err(|_| "INVALID_CIVIL_TIME"))
        .transpose()?;
    let interval = candidate_interval()?;
    match optional_non_empty_env("ASTRAL_TIME_PRECISION").as_deref() {
        Some("exact") if interval.is_none() => Ok(CivilPrecision::Exact {
            time: candidate_required("ASTRAL_BIRTH_TIME", "INVALID_CIVIL_TIME")?,
            timezone: zone.ok_or("INVALID_CIVIL_TIME")?,
            utc_offset_seconds: offset,
        }),
        Some("approximate") => Ok(CivilPrecision::Approximate {
            time: candidate_required("ASTRAL_BIRTH_TIME", "INVALID_CIVIL_TIME")?,
            timezone: zone,
            utc_offset_seconds: offset,
            interval,
        }),
        Some("unknown")
            if interval.is_none()
                && offset.is_none()
                && optional_non_empty_env("ASTRAL_BIRTH_TIME").is_none() =>
        {
            Ok(CivilPrecision::Unknown { timezone: zone })
        }
        _ => Err("INVALID_CIVIL_TIME"),
    }
}

fn candidate_interval() -> Result<Option<CivilInterval>, &'static str> {
    match (
        optional_non_empty_env("ASTRAL_WINDOW_START"),
        optional_non_empty_env("ASTRAL_WINDOW_END"),
    ) {
        (None, None) => Ok(None),
        (Some(start), Some(end)) => Ok(Some(CivilInterval {
            start: start.parse().map_err(|_| "INVALID_CIVIL_INTERVAL")?,
            end: end.parse().map_err(|_| "INVALID_CIVIL_INTERVAL")?,
        })),
        _ => Err("INVALID_CIVIL_INTERVAL"),
    }
}

fn candidate_required<T: std::str::FromStr>(
    name: &str,
    code: &'static str,
) -> Result<T, &'static str> {
    optional_non_empty_env(name)
        .ok_or(code)?
        .parse()
        .map_err(|_| code)
}
