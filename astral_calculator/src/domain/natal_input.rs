//! Module astral_calculator\src\domain\natal_input.rs du moteur astral_calculator.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AstrologyProfile {
    Traditional,
    Modern,
}

impl AstrologyProfile {
    pub fn code(self) -> &'static str {
        match self {
            Self::Traditional => "traditional",
            Self::Modern => "modern",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CandidateSelection {
    pub astrology_profile: AstrologyProfile,
    pub reference_version_id: i32,
    pub interpretation_profile_code: Option<String>,
    pub predictive_profile_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CandidateRequest<T> {
    pub subject_label: Option<String>,
    pub selection: CandidateSelection,
    pub input: T,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CandidateLocation {
    pub latitude_deg: f64,
    pub longitude_deg: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CivilInterval {
    pub start: NaiveDateTime,
    pub end: NaiveDateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "precision", rename_all = "snake_case", deny_unknown_fields)]
pub enum CivilPrecision {
    Exact {
        time: NaiveTime,
        timezone: String,
        utc_offset_seconds: Option<i32>,
    },
    Approximate {
        time: NaiveTime,
        timezone: Option<String>,
        utc_offset_seconds: Option<i32>,
        interval: Option<CivilInterval>,
    },
    Unknown {
        timezone: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CandidateSystems {
    pub zodiacal_reference_system: String,
    pub coordinate_reference_system: String,
    pub house_system: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CandidateBirth {
    pub date: NaiveDate,
    pub precision: CivilPrecision,
    pub location: Option<CandidateLocation>,
    pub systems: CandidateSystems,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
/// Structure NatalChartInput.
pub struct NatalChartInput {
    pub subject_label: Option<String>,
    pub birth_datetime_utc: DateTime<Utc>,
    pub latitude_deg: f64,
    pub longitude_deg: f64,
    pub altitude_m: Option<f64>,
    pub reference_version_id: i32,
    pub calculation_profile_id: Option<i32>,
    pub zodiacal_reference_system_id: i32,
    pub coordinate_reference_system_id: i32,
    pub house_system_id: i32,
    pub product_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_idempotency_key: Option<String>,
}

impl NatalChartInput {
    /// Fonction product_code.
    pub fn product_code(&self) -> &str {
        self.product_code.as_deref().unwrap_or("basic")
    }
}

#[derive(Debug, Clone)]
/// Structure RuntimeOptions.
pub struct RuntimeOptions {
    pub engine_version: String,
    pub ephemeris_version: String,
    pub stale_after_seconds: i32,
}

impl Default for RuntimeOptions {
    /// Fonction default.
    fn default() -> Self {
        Self {
            engine_version: env!("CARGO_PKG_VERSION").to_string(),
            ephemeris_version: default_ephemeris_version(),
            stale_after_seconds: 900,
        }
    }
}

fn default_ephemeris_version() -> String {
    option_env!("ASTRAL_DEFAULT_EPHEMERIS_VERSION")
        .unwrap_or("se-2026a")
        .to_string()
}

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
