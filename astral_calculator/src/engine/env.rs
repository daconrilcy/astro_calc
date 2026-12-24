use crate::application::ports::ReferenceSystemCatalog;
use crate::domain::{
    AstrologyProfile, CandidateBirth, CandidateLocation, CandidateRequest, CandidateSelection,
    CandidateSystems, CivilInterval, CivilPrecision,
};

fn optional_non_empty_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// Fonction required_parse.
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
