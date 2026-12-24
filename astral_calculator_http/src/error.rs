//! Fabrique les reponses d'erreur HTTP normalisees pour l'API calculateur.
//! Le module centralise les codes, les messages et les conversions d'erreurs
//! internes afin de conserver un format stable cote client.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::{json, Value};
use tracing::error;
use uuid::Uuid;

/// Construit une reponse d'erreur JSON standardisee.
/// Tous les chemins d'erreur HTTP du service passent par cette fonction.
pub fn error_response(
    status: StatusCode,
    code: &str,
    message: impl Into<String>,
    details: Option<Value>,
) -> Response {
    let body = json!({
        "status": "failed",
        "error": {
            "code": code,
            "message": message.into(),
            "details": details.unwrap_or_else(|| json!({}))
        },
        "request_id": Uuid::new_v4().to_string()
    });
    (status, Json(body)).into_response()
}

/// Produit une erreur 401 pour les requetes non authentifiees.
pub fn unauthorized() -> Response {
    error_response(
        StatusCode::UNAUTHORIZED,
        "UNAUTHORIZED",
        "Missing or invalid API key.",
        None,
    )
}

/// Produit une erreur 422 pour les payloads invalides ou incoherents.
pub fn validation_failed(message: impl Into<String>, details: Option<Value>) -> Response {
    error_response(
        StatusCode::UNPROCESSABLE_ENTITY,
        "VALIDATION_FAILED",
        message,
        details,
    )
}

/// Produit une erreur 503 lorsque le service n'est pas pret a traiter la requete.
pub fn service_not_ready(message: impl Into<String>, details: Value) -> Response {
    error_response(
        StatusCode::SERVICE_UNAVAILABLE,
        "SERVICE_NOT_READY",
        message,
        Some(details),
    )
}

/// Produit une erreur 500 pour les defaillances internes non detaillees au client.
pub fn internal_error(message: impl Into<String>) -> Response {
    error_response(
        StatusCode::INTERNAL_SERVER_ERROR,
        "INTERNAL_ERROR",
        message,
        None,
    )
}

/// Produit une erreur 422 pour un echec de calcul metier.
pub fn calculation_failed(message: impl Into<String>, details: Option<Value>) -> Response {
    error_response(
        StatusCode::UNPROCESSABLE_ENTITY,
        "CALCULATION_FAILED",
        message,
        details,
    )
}

/// Convertit un rejet de JSON Axum en reponse d'erreur compatible API.
pub fn json_rejection(rejection: axum::extract::rejection::JsonRejection) -> Response {
    validation_failed(
        "Request body must be valid JSON.",
        Some(json!({ "errors": [rejection.to_string()] })),
    )
}

/// Transforme une erreur runtime du moteur en reponse HTTP adaptee.
pub fn map_runtime_error(err: astral_calculator::runtime::RuntimeError) -> Response {
    match err {
        astral_calculator::runtime::RuntimeError::InvalidEngineRequest(msg) => {
            validation_failed(msg, None)
        }
        astral_calculator::runtime::RuntimeError::EphemerisUnavailable(msg) => error_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "EPHEMERIS_UNAVAILABLE",
            msg,
            None,
        ),
        astral_calculator::runtime::RuntimeError::EphemerisCoverage(msg) => error_response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "EPHEMERIS_OUT_OF_RANGE",
            msg,
            None,
        ),
        astral_calculator::runtime::RuntimeError::InvalidHouseGeometry(msg) => error_response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "INVALID_HOUSE_GEOMETRY",
            msg,
            None,
        ),
        astral_calculator::runtime::RuntimeError::Ephemeris(msg) => error_response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "EPHEMERIS_NOT_FOUND",
            msg,
            None,
        ),
        astral_calculator::runtime::RuntimeError::InvalidRuntimeTable(msg) => error_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "REFERENCE_DATA_MISSING",
            msg,
            None,
        ),
        astral_calculator::runtime::RuntimeError::InvalidProjectionReasonDefinition(msg) => {
            error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "REFERENCE_DATA_MISSING",
                msg,
                None,
            )
        }
        astral_calculator::runtime::RuntimeError::InvalidProjectionLabelDefinition(msg) => {
            error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "REFERENCE_DATA_MISSING",
                msg,
                None,
            )
        }
        astral_calculator::runtime::RuntimeError::Database(err) => {
            error!(error = %err, "database error");
            internal_error("An internal database error occurred.")
        }
        astral_calculator::runtime::RuntimeError::RunningCalculationInProgress {
            idempotency_key,
            chart_calculation_id,
        } => error_response(
            StatusCode::CONFLICT,
            "CALCULATION_IN_PROGRESS",
            "A calculation is already running for this idempotency key.",
            Some(json!({
                "idempotency_key": idempotency_key,
                "chart_calculation_id": chart_calculation_id
            })),
        ),
        astral_calculator::runtime::RuntimeError::Json(err) => validation_failed(
            "invalid JSON payload",
            Some(json!({ "errors": [err.to_string()] })),
        ),
    }
}

/// Traduction des erreurs de fenêtre sans exposer de données d'entrée.
pub fn window_error(
    error: astral_calculator::application::window_calculation::WindowError,
) -> Response {
    use astral_calculator::application::window_calculation::WindowError as E;
    let (status, code, message) = match error {
        E::Unauthorized => (
            StatusCode::UNAUTHORIZED,
            "UNAUTHORIZED",
            "Authentication required.",
        ),
        E::Forbidden => (StatusCode::FORBIDDEN, "WINDOW_FORBIDDEN", "Access denied."),
        E::Conflict => (
            StatusCode::CONFLICT,
            "WINDOW_CONFLICT",
            "Key belongs to another request.",
        ),
        E::VersionChanged => (
            StatusCode::CONFLICT,
            "WINDOW_VERSION_CHANGED",
            "Submit a new request with a new key.",
        ),
        E::Expired => (StatusCode::GONE, "WINDOW_EXPIRED", "Submit a new request."),
        E::NotFound => (
            StatusCode::NOT_FOUND,
            "WINDOW_NOT_FOUND",
            "Window not found.",
        ),
        E::Quota => (
            StatusCode::TOO_MANY_REQUESTS,
            "WINDOW_QUOTA",
            "Requester quota exceeded.",
        ),
        E::GlobalQuota => (
            StatusCode::SERVICE_UNAVAILABLE,
            "WINDOW_SATURATED",
            "Global capacity exhausted. Retry later.",
        ),
        E::Closed => (
            StatusCode::SERVICE_UNAVAILABLE,
            "WINDOW_STOPPED",
            "Calculation is stopped. Retry when available.",
        ),
        E::SourceUnavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            "WINDOW_SOURCE_UNAVAILABLE",
            "Required ephemeris source unavailable.",
        ),
        E::ReferencesUnavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            "WINDOW_REFERENCES_UNAVAILABLE",
            "Required reference data unavailable.",
        ),
        E::TaskUnavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            "WINDOW_TASK_UNAVAILABLE",
            "Calculation task unavailable. Retry later.",
        ),
        E::Unavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            "WINDOW_DEPENDENCY_UNAVAILABLE",
            "Calculation dependency unavailable.",
        ),
        E::Timeout => (
            StatusCode::GATEWAY_TIMEOUT,
            "WINDOW_TIMEOUT",
            "Calculation deadline exceeded.",
        ),
        E::Invalid(cause) => return window_invalid(cause),
        E::Internal(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            "WINDOW_INTERNAL",
            "Calculation failed.",
        ),
    };
    error_response(status, code, message, None)
}

fn window_invalid(
    cause: astral_calculator::application::window_calculation::WindowInvalidCause,
) -> Response {
    use astral_calculator::application::window_calculation::WindowInvalidCause as C;
    let (code, field, action) = match cause {
        C::Selection => (
            "WINDOW_INVALID_SELECTION",
            "selection",
            "Select a valid profile.",
        ),
        C::Timezone => (
            "WINDOW_INVALID_TIMEZONE",
            "timezone",
            "Provide a valid, unambiguous civil time and offset.",
        ),
        C::Interval => (
            "WINDOW_INVALID_INTERVAL",
            "precision",
            "Provide a valid civil interval within the profile limit.",
        ),
        C::System => (
            "WINDOW_INVALID_SYSTEM",
            "systems",
            "Select supported reference systems.",
        ),
        C::Location => (
            "WINDOW_INVALID_LOCATION",
            "location",
            "Provide valid coordinates.",
        ),
        C::Geometry => (
            "WINDOW_INVALID_GEOMETRY",
            "location",
            "Choose a compatible location and house system.",
        ),
        C::Coverage => (
            "WINDOW_OUTSIDE_COVERAGE",
            "date",
            "Choose a date within ephemeris coverage.",
        ),
    };
    error_response(
        StatusCode::UNPROCESSABLE_ENTITY,
        code,
        action,
        Some(json!({"field": field, "action": action})),
    )
}

pub(crate) fn bad_window_request() -> Response {
    error_response(
        StatusCode::BAD_REQUEST,
        "WINDOW_BAD_REQUEST",
        "Invalid window request structure.",
        None,
    )
}

/// Candidate errors expose stable causes without echoing input or credentials.
pub(crate) fn candidate_runtime_error(error: astral_calculator::runtime::RuntimeError) -> Response {
    use astral_calculator::runtime::RuntimeError as E;
    let (code, field, action) = error.diagnostic();
    let status = match &error {
        _ if code == "INTERNAL_ERROR" => StatusCode::INTERNAL_SERVER_ERROR,
        E::InvalidEngineRequest(_) if code == "CHART_INCOMPATIBLE" => StatusCode::CONFLICT,
        E::InvalidEngineRequest(_) | E::InvalidHouseGeometry(_) | E::EphemerisCoverage(_) => {
            StatusCode::UNPROCESSABLE_ENTITY
        }
        E::EphemerisUnavailable(_)
        | E::Ephemeris(_)
        | E::InvalidRuntimeTable(_)
        | E::InvalidProjectionReasonDefinition(_)
        | E::InvalidProjectionLabelDefinition(_)
        | E::Database(_) => StatusCode::SERVICE_UNAVAILABLE,
        E::RunningCalculationInProgress { .. } => StatusCode::CONFLICT,
        E::Json(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };
    let mut details = json!({"field": field, "action": action});
    if let E::EphemerisUnavailable(message) = &error {
        if let Some(filename) = missing_swiss_filename(message) {
            details["source_file"] = json!(filename);
        }
    }
    error_response(status, code, action, Some(details))
}

/// Accept only the native diagnostic format and a Swiss source basename.
fn missing_swiss_filename(message: &str) -> Option<&str> {
    let (name, flags) = message
        .strip_prefix("required ")?
        .split_once(" unavailable (native flags ")?;
    flags
        .strip_suffix("); check ephemeris files")?
        .parse::<i32>()
        .ok()?;
    let stem = name.strip_suffix(".se1")?;
    let (family, block) = stem.split_at_checked(5)?;
    if !matches!(
        family,
        "sepl_" | "seplm" | "semo_" | "semom" | "seas_" | "seasm"
    ) || block.len() != 2
        || !block.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    Some(name)
}
