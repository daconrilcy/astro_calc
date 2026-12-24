//! Module astral_calculator\src\shared\error.rs du moteur astral_calculator.

use thiserror::Error;

#[derive(Debug, Error)]
/// Enum RuntimeError.
pub enum RuntimeError {
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("ephemeris error: {0}")]
    Ephemeris(String),
    #[error("ephemeris source unavailable: {0}")]
    EphemerisUnavailable(String),
    #[error("ephemeris date outside coverage: {0}")]
    EphemerisCoverage(String),
    #[error("invalid house geometry: {0}")]
    InvalidHouseGeometry(String),
    #[error("invalid runtime table: {0}")]
    InvalidRuntimeTable(String),
    #[error("calculation is already running for idempotency key {idempotency_key}")]
    RunningCalculationInProgress {
        idempotency_key: String,
        chart_calculation_id: i32,
    },
    #[error("invalid engine request: {0}")]
    InvalidEngineRequest(String),
    #[error("invalid projection reason definition: {0}")]
    InvalidProjectionReasonDefinition(String),
    #[error("invalid projection label definition: {0}")]
    InvalidProjectionLabelDefinition(String),
}

impl RuntimeError {
    /// Cause publique commune aux adaptateurs CLI et HTTP, sans données d’entrée.
    pub fn diagnostic(&self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::InvalidRuntimeTable(message)
                if message.starts_with("inconsistent autonomous natal facts")
                    || message.starts_with("invalid candidate geometry")
                    || message.starts_with("candidate reference system mismatch")
                    || message.starts_with("invalid position facts")
                    || message.starts_with("inconsistent profiled aspect facts")
                    || message.starts_with("inconsistent chart calculation profile")
                    || message.starts_with("invalid instant facts") =>
            {
                ("INTERNAL_ERROR", "request", "Calculation invariant failed.")
            }
            Self::InvalidEngineRequest(message) => match message.as_str() {
                "stale or incompatible natal chart"
                | "linked chart profile or revision mismatch"
                | "compatible linked chart not found" => (
                    "CHART_INCOMPATIBLE",
                    "chart_calculation_id",
                    "Submit a compatible natal chart.",
                ),
                "invalid civil timezone"
                | "invalid, ambiguous or inconsistent civil time"
                | "nonexistent civil date"
                | "offset requires timezone" => (
                    "INVALID_CIVIL_TIME",
                    "precision",
                    "Provide a valid civil time, timezone and offset.",
                ),
                "invalid approximate civil interval"
                | "invalid or ambiguous civil interval boundaries"
                | "time must use whole seconds" => (
                    "INVALID_CIVIL_INTERVAL",
                    "precision",
                    "Provide a valid civil interval in whole seconds.",
                ),
                "unsupported zodiacal, coordinate or house reference system" => (
                    "UNSUPPORTED_REFERENCE_SYSTEM",
                    "systems",
                    "Select supported reference systems.",
                ),
                "invalid candidate profile selection" => (
                    "INVALID_PROFILE_SELECTION",
                    "selection",
                    "Select a valid published profile.",
                ),
                _ if message.starts_with("birth.location.latitude")
                    || message.starts_with("birth.location.longitude") =>
                {
                    ("INVALID_LOCATION", "location", "Provide valid coordinates.")
                }
                _ => (
                    "INVALID_CALCULATION_INPUT",
                    "request",
                    "Check the calculation input.",
                ),
            },
            Self::InvalidHouseGeometry(_) => (
                "INVALID_HOUSE_GEOMETRY",
                "location",
                "Choose a compatible location and house system.",
            ),
            Self::EphemerisCoverage(_) => (
                "EPHEMERIS_OUT_OF_RANGE",
                "date",
                "Choose a date within available ephemeris coverage.",
            ),
            Self::EphemerisUnavailable(_) | Self::Ephemeris(_) => (
                "EPHEMERIS_UNAVAILABLE",
                "date",
                "Required ephemeris source is unavailable.",
            ),
            Self::InvalidRuntimeTable(_)
            | Self::InvalidProjectionReasonDefinition(_)
            | Self::InvalidProjectionLabelDefinition(_) => (
                "REFERENCE_DATA_UNAVAILABLE",
                "selection",
                "Required reference data is unavailable.",
            ),
            Self::Database(_) => (
                "DEPENDENCY_UNAVAILABLE",
                "request",
                "Calculation dependency is unavailable.",
            ),
            Self::RunningCalculationInProgress { .. } => (
                "CALCULATION_IN_PROGRESS",
                "idempotency-key",
                "A calculation is already running.",
            ),
            Self::Json(_) => ("INTERNAL_ERROR", "request", "Calculation invariant failed."),
        }
    }

    /// Fonction code.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Database(_) => "database_error",
            Self::Json(_) => "json_error",
            Self::Ephemeris(_) => "ephemeris_error",
            Self::EphemerisUnavailable(_) => "ephemeris_unavailable",
            Self::EphemerisCoverage(_) => "ephemeris_out_of_range",
            Self::InvalidHouseGeometry(_) => "invalid_house_geometry",
            Self::InvalidRuntimeTable(_) => "invalid_runtime_table",
            Self::RunningCalculationInProgress { .. } => "running_calculation_in_progress",
            Self::InvalidEngineRequest(_) => "invalid_engine_request",
            Self::InvalidProjectionReasonDefinition(_) => "invalid_projection_reason_definition",
            Self::InvalidProjectionLabelDefinition(_) => "invalid_projection_label_definition",
        }
    }
}
