use astral_contracts::ErrorResponseCommon;
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum GatewayError {
    #[error("{0}")]
    BadRequest(String),
    #[error("{0}")]
    Upstream(String),
    #[error("{0}")]
    Internal(String),
    #[error("calculator rejected request")]
    Diagnostic {
        status: u16,
        code: String,
        field: Option<String>,
    },
    #[error("authentication required")]
    Unauthorized,
    #[error("upstream deadline exceeded")]
    Timeout,
    #[error("contract migration required")]
    MigrationRequired,
    #[error("contract migration required")]
    HoroscopeMigrationRequired(&'static str),
    #[error("invalid calculator response")]
    InvalidUpstream,
    #[error("{0}")]
    Unavailable(String),
}

impl GatewayError {
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::BadRequest(message.into())
    }

    pub fn upstream(message: impl Into<String>) -> Self {
        Self::Upstream(message.into())
    }

    pub fn unavailable(code: impl Into<String>) -> Self {
        Self::Unavailable(code.into())
    }

    pub fn invalid_upstream() -> Self {
        Self::InvalidUpstream
    }

    pub fn calculator(status: u16, body: &Value) -> Self {
        let code = body.pointer("/error/code").and_then(Value::as_str);
        let Some(code) = code.filter(|s| {
            !s.is_empty()
                && s.len() <= 80
                && s.bytes()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_')
        }) else {
            return Self::InvalidUpstream;
        };
        if !matches!(
            status,
            400 | 401 | 403 | 404 | 409 | 410 | 422 | 429 | 500 | 503 | 504
        ) {
            return Self::InvalidUpstream;
        }
        let field = body
            .pointer("/error/details/field")
            .and_then(Value::as_str)
            .filter(|field| {
                matches!(
                    *field,
                    "request"
                        | "selection"
                        | "timezone"
                        | "precision"
                        | "systems"
                        | "location"
                        | "date"
                        | "birth"
                        | "calculation_type"
                        | "chart"
                        | "idempotency_key"
                )
            })
            .map(str::to_owned);
        Self::Diagnostic {
            status,
            code: code.to_owned(),
            field,
        }
    }
}

impl IntoResponse for GatewayError {
    fn into_response(self) -> Response {
        let (status, code, message) = match &self {
            Self::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "UNAUTHORIZED",
                "Valid credentials required.".into(),
            ),
            Self::Timeout => (
                StatusCode::GATEWAY_TIMEOUT,
                "CALCULATOR_TIMEOUT",
                "Calculator deadline exceeded.".into(),
            ),
            Self::MigrationRequired => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "CONTRACT_MIGRATION_REQUIRED",
                "Submit natal_reading_request_v3 with an explicit astrology profile.".into(),
            ),
            Self::HoroscopeMigrationRequired(version) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "CONTRACT_MIGRATION_REQUIRED",
                format!(
                    "Submit {version} with an explicit astrology profile and reference version."
                ),
            ),
            Self::BadRequest(_) => (StatusCode::BAD_REQUEST, "INVALID_INPUT", self.to_string()),
            Self::Upstream(_) | Self::InvalidUpstream => (
                StatusCode::BAD_GATEWAY,
                "UPSTREAM_FAILURE",
                "Upstream response unavailable.".into(),
            ),
            Self::Internal(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL_ERROR",
                "Request failed.".into(),
            ),
            Self::Unavailable(_) => (
                StatusCode::SERVICE_UNAVAILABLE,
                "CALCULATOR_UNAVAILABLE",
                "Calculator unavailable.".into(),
            ),
            Self::Diagnostic {
                status,
                code,
                field,
            } => {
                let status = StatusCode::from_u16(*status).unwrap_or(StatusCode::BAD_GATEWAY);
                let details = field.as_ref().map(|field| json!({
                    "field":field, "action":"Check the selected input or retry when the service is available."
                }));
                return (
                    status,
                    Json(json!({"status":"failed","error":{"code":code,
                    "message":"Calculator rejected or could not complete the request.", "details":details}})),
                )
                    .into_response();
            }
        };
        let error = ErrorResponseCommon {
            code: code.into(),
            message,
            details: None,
        };
        (status, Json(json!({"status":"failed","error":error}))).into_response()
    }
}
