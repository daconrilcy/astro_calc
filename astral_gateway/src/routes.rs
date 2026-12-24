use std::sync::Arc;

use astral_contracts::{NatalVariant, ProductTier};
use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode, Uri},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde_json::json;
use tokio::net::TcpListener;
use tower_http::{timeout::TimeoutLayer, trace::TraceLayer};

use crate::{
    clients::{HttpCalculatorClient, HttpLlmClient},
    config::AppConfig,
    contracts::NatalReadingRequestV3,
    error::GatewayError,
    horoscope::{GenerateHoroscopeDailyReadingUseCase, GenerateHoroscopePeriodReadingUseCase},
    natal::NatalGatewayPolicy,
    ports::CalculationAccess,
    state::AppState,
};

pub fn router(state: AppState) -> Router {
    router_with_timeout(state, request_timeout_with_margin(900_000))
}

#[doc(hidden)]
pub fn request_timeout_with_margin(timeout_ms: u64) -> std::time::Duration {
    std::time::Duration::from_millis(timeout_ms.max(1_000) + 5_000)
}

pub fn router_with_timeout(state: AppState, request_timeout: std::time::Duration) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/health/live", get(health))
        .route("/health/ready", get(health_ready))
        .route("/v2/natal/simplified/free", post(natal_route))
        .route("/v2/natal/simplified/free/inspect", post(natal_route))
        .route("/v2/natal/simplified/basic", post(natal_route))
        .route("/v2/natal/simplified/basic/inspect", post(natal_route))
        .route("/v2/natal/simplified/premium", post(natal_route))
        .route("/v2/natal/simplified/premium/inspect", post(natal_route))
        .route("/v2/natal/full/free", post(natal_route))
        .route("/v2/natal/full/free/inspect", post(natal_route))
        .route("/v2/natal/full/basic", post(natal_route))
        .route("/v2/natal/full/basic/inspect", post(natal_route))
        .route("/v2/natal/full/premium", post(natal_route))
        .route("/v2/natal/full/premium/inspect", post(natal_route))
        .route("/v2/horoscope/daily/free", post(horoscope_route))
        .route("/v2/horoscope/daily/basic", post(horoscope_route))
        .route("/v2/horoscope/daily/premium", post(horoscope_route))
        .route("/v2/horoscope/period/free", post(horoscope_route))
        .route("/v2/horoscope/period/basic", post(horoscope_route))
        .route("/v2/horoscope/period/premium", post(horoscope_route))
        .with_state(state)
        .layer(TraceLayer::new_for_http())
        .layer(TimeoutLayer::with_status_code(
            axum::http::StatusCode::REQUEST_TIMEOUT,
            request_timeout,
        ))
}

async fn health() -> impl IntoResponse {
    Json(json!({ "status": "ok", "service": "astral_gateway" }))
}

async fn health_ready() -> impl IntoResponse {
    Json(json!({ "status": "ready", "service": "astral_gateway" }))
}

async fn natal_route(
    State(state): State<AppState>,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Result<impl IntoResponse, GatewayError> {
    let path = uri.path();
    let parts: Vec<_> = path.split('/').collect();
    let variant = match parts.get(3) {
        Some(&"full") => NatalVariant::Full,
        Some(&"simplified") => NatalVariant::Simplified,
        _ => return Err(GatewayError::bad_request("Invalid natal route.")),
    };
    let tier = match parts.get(4) {
        Some(&"free") => ProductTier::Free,
        Some(&"basic") => ProductTier::Basic,
        Some(&"premium") => ProductTier::Premium,
        _ => return Err(GatewayError::bad_request("Invalid natal route.")),
    };
    let value: serde_json::Value = serde_json::from_slice(&body)
        .map_err(|_| GatewayError::bad_request("INVALID_REQUEST_STRUCTURE"))?;
    let version = value
        .get("request_contract_version")
        .and_then(serde_json::Value::as_str);
    if version.is_some_and(|v| v != "natal_reading_request_v3")
        || (version.is_none()
            && value.get("context").is_some()
            && value.get("birth").is_some()
            && value.get("astrology_profile").is_none())
    {
        return Err(GatewayError::MigrationRequired);
    }
    let request: NatalReadingRequestV3 = serde_json::from_value(value)
        .map_err(|_| GatewayError::bad_request("INVALID_REQUEST_STRUCTURE"))?;
    let access = calculation_access(&headers)?;
    if access.resume
        && matches!(
            request.birth.precision,
            astral_contracts::CivilPrecision::Exact { .. }
        )
    {
        return Err(GatewayError::bad_request(
            "Resume is only available for a calculation window.",
        ));
    }
    let result = state
        .natal_use_case()
        .run(
            NatalGatewayPolicy { variant, tier },
            request,
            access,
            path,
            parts.get(5) == Some(&"inspect"),
        )
        .await?;
    let status = if result["contract_version"] == "natal_calculation_progress_v1" {
        StatusCode::ACCEPTED
    } else {
        StatusCode::OK
    };
    Ok((status, Json(result)))
}

fn calculation_access(headers: &HeaderMap) -> Result<CalculationAccess, GatewayError> {
    fn single<'a>(headers: &'a HeaderMap, name: &'static str) -> Option<&'a str> {
        let mut values = headers.get_all(name).iter();
        let value = values.next()?.to_str().ok()?;
        values.next().is_none().then_some(value)
    }
    let key = single(headers, "idempotency-key")
        .filter(|s| !s.is_empty() && s.len() <= 128 && s.bytes().all(|c| c.is_ascii_graphic()))
        .ok_or_else(|| GatewayError::bad_request("Invalid idempotency-key."))?;
    let secret = single(headers, "x-window-resume-secret")
        .filter(|s| {
            (32..=128).contains(&s.len())
                && s.len() % 2 == 0
                && s.bytes().all(|c| c.is_ascii_hexdigit())
        })
        .ok_or(GatewayError::Unauthorized)?;
    let resume = if headers.contains_key("x-window-resume") {
        if single(headers, "x-window-resume") != Some("true") {
            return Err(GatewayError::bad_request("Invalid resume header."));
        }
        true
    } else {
        false
    };
    Ok(CalculationAccess {
        idempotency_key: key.into(),
        resume_secret: secret.into(),
        resume,
    })
}

async fn horoscope_route(
    State(state): State<AppState>,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<serde_json::Value>, GatewayError> {
    use astral_contracts::*;
    let (service, period) = match uri.path() {
        "/v2/horoscope/daily/free" => (HOROSCOPE_FREE_DAILY_SERVICE_CODE, false),
        "/v2/horoscope/daily/basic" => (HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE, false),
        "/v2/horoscope/daily/premium" => {
            (HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE, false)
        }
        "/v2/horoscope/period/free" => (HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE, true),
        "/v2/horoscope/period/basic" => (HOROSCOPE_BASIC_NEXT_7_DAYS_NATAL_SERVICE_CODE, true),
        "/v2/horoscope/period/premium" => (HOROSCOPE_PREMIUM_NEXT_7_DAYS_NATAL_SERVICE_CODE, true),
        _ => return Err(GatewayError::bad_request("Invalid horoscope route.")),
    };
    let request = serde_json::from_slice(&body)
        .map_err(|_| GatewayError::bad_request("INVALID_REQUEST_STRUCTURE"))?;
    crate::horoscope::validate_public_request(service, &request)?;
    let access = calculation_access(&headers)?;
    if access.resume {
        return Err(GatewayError::bad_request(
            "Horoscopes do not support window resume.",
        ));
    }
    let response = if period {
        GenerateHoroscopePeriodReadingUseCase::new(state.calculator, state.llm)
            .execute(service, request, &access)
            .await?
    } else {
        GenerateHoroscopeDailyReadingUseCase::new(state.calculator, state.llm)
            .execute(service, request, &access)
            .await?
    };
    Ok(Json(serde_json::to_value(response).map_err(|_| {
        GatewayError::Internal("serialization failed".into())
    })?))
}

pub async fn serve(config: AppConfig) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let calculator = HttpCalculatorClient::new(
        config.calculator_base_url,
        config.calculator_api_key,
        config.request_timeout_ms,
    )?;
    let llm = HttpLlmClient::new(
        config.llm_base_url,
        config.llm_api_key,
        config.request_timeout_ms,
    )?;
    let state = AppState {
        calculator: Arc::new(calculator),
        llm: Arc::new(llm),
    };
    let app = router_with_timeout(
        state,
        request_timeout_with_margin(config.request_timeout_ms),
    );
    let listener = TcpListener::bind(&config.bind_addr).await?;
    tracing::info!(addr = %config.bind_addr, "astral_gateway listening");
    axum::serve(listener, app).await?;
    Ok(())
}
