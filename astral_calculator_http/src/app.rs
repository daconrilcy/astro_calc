//! Assemble l'application HTTP avec les couches transverses appliquees au routeur.
//! Ce module ne porte pas de logique metier: il compose le routage, les limites de
//! requetes, le timeout et la verification de cle API autour de `routes`.

use std::time::Duration;

use axum::http::StatusCode;
use axum::Router;
use tower_http::{limit::RequestBodyLimitLayer, timeout::TimeoutLayer, trace::TraceLayer};

use crate::auth::require_api_key;
use crate::routes;
use crate::state::AppState;

/// Construit le routeur HTTP complet a partir de l'etat partage.
/// L'ordre des couches est volontairement centralise ici pour garder le point
/// d'entree du serveur lisible et facile a auditer.
pub fn build_app(state: AppState) -> Router {
    let timeout = Duration::from_millis(state.config.request_timeout_ms);
    routes::router(state.clone())
        .layer(RequestBodyLimitLayer::new(state.config.max_body_bytes))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::GATEWAY_TIMEOUT,
            timeout,
        ))
        .layer(axum::middleware::from_fn_with_state(state, require_api_key))
        .layer(TraceLayer::new_for_http())
}

/// Isolated candidate router. The running server continues to use build_app.
pub fn build_candidate_app(state: AppState) -> Router {
    let policy = match state.config.window_policy() {
        Ok(policy) => policy,
        Err(_) => {
            return Router::new().fallback(|| async {
                crate::error::service_not_ready(
                    "Candidate window policy unavailable.",
                    serde_json::json!({}),
                )
            })
        }
    };
    build_candidate_app_with_policy(state, policy)
}

/// Construct the candidate router with an explicit window policy.
pub fn build_candidate_app_with_policy(
    mut state: AppState,
    mut policy: astral_calculator::application::ports::WindowPolicy,
) -> Router {
    let registry =
        match crate::schema_registry::SchemaRegistry::candidate_from_dir(&state.config.schemas_dir)
        {
            Ok(registry) => registry,
            Err(_) => {
                return Router::new().fallback(|| async {
                    crate::error::service_not_ready(
                        "Candidate schema registry unavailable.",
                        serde_json::json!({}),
                    )
                })
            }
        };
    state.schema_registry = std::sync::Arc::new(registry);
    policy.timeout = policy
        .timeout
        .min(Duration::from_millis(state.config.request_timeout_ms));
    let config = state.config.clone();
    let candidate = crate::state::CandidateHttpState::new(state.clone(), policy);
    candidate.windows.start_maintenance();
    crate::routes::candidate_public_router(candidate.clone())
        .merge(routes::candidate_router(candidate))
        .layer(RequestBodyLimitLayer::new(config.max_body_bytes))
        .layer(axum::middleware::from_fn_with_state(config, window_timeout))
}

/// Routeur candidat de recette, à raccorder au serveur lors de la bascule prévue.
pub fn build_window_app<N, E, W>(state: crate::state::WindowHttpState<N, E, W>) -> Router
where
    N: astral_calculator::application::window_calculation::WindowPreparation + 'static,
    E: astral_calculator::astrology::ephemeris::EphemerisEngine + Send + Sync + 'static,
    W: astral_calculator::application::ports::WindowStore + 'static,
{
    state.service.start_maintenance();
    let config = state.config.clone();
    Router::new()
        .route(
            "/v1/internal/calculations/natal",
            axum::routing::post(window_natal::<N, E, W>),
        )
        .route(
            "/v1/internal/calculations/natal/simplified",
            axum::routing::post(window_simplified::<N, E, W>),
        )
        .with_state(state)
        .layer(RequestBodyLimitLayer::new(config.max_body_bytes))
        .layer(axum::middleware::from_fn_with_state(
            config.clone(),
            window_timeout,
        ))
        .layer(axum::middleware::from_fn_with_state(config, window_auth))
}

async fn window_auth(
    axum::extract::State(config): axum::extract::State<crate::config::AppConfig>,
    mut request: axum::http::Request<axum::body::Body>,
    next: axum::middleware::Next,
) -> axum::response::Response {
    match crate::auth::window_headers(&config, request.headers()) {
        Ok(headers) => {
            request.extensions_mut().insert(headers);
            next.run(request).await
        }
        Err(response) => response,
    }
}

async fn window_natal<N, E, W>(
    state: axum::extract::State<crate::state::WindowHttpState<N, E, W>>,
    headers: axum::extract::Extension<crate::auth::WindowHeaders>,
    body: axum::body::Bytes,
) -> axum::response::Response
where
    N: astral_calculator::application::window_calculation::WindowPreparation + 'static,
    E: astral_calculator::astrology::ephemeris::EphemerisEngine + Send + Sync + 'static,
    W: astral_calculator::application::ports::WindowStore + 'static,
{
    calculate_window(
        state.0,
        headers.0,
        body,
        astral_calculator::application::window_calculation::WindowProduct::Natal,
    )
    .await
}

async fn window_simplified<N, E, W>(
    state: axum::extract::State<crate::state::WindowHttpState<N, E, W>>,
    headers: axum::extract::Extension<crate::auth::WindowHeaders>,
    body: axum::body::Bytes,
) -> axum::response::Response
where
    N: astral_calculator::application::window_calculation::WindowPreparation + 'static,
    E: astral_calculator::astrology::ephemeris::EphemerisEngine + Send + Sync + 'static,
    W: astral_calculator::application::ports::WindowStore + 'static,
{
    calculate_window(
        state.0,
        headers.0,
        body,
        astral_calculator::application::window_calculation::WindowProduct::Simplified,
    )
    .await
}

async fn calculate_window<N, E, W>(
    state: crate::state::WindowHttpState<N, E, W>,
    headers: crate::auth::WindowHeaders,
    body: axum::body::Bytes,
    product: astral_calculator::application::window_calculation::WindowProduct,
) -> axum::response::Response
where
    N: astral_calculator::application::window_calculation::WindowPreparation + 'static,
    E: astral_calculator::astrology::ephemeris::EphemerisEngine + Send + Sync + 'static,
    W: astral_calculator::application::ports::WindowStore + 'static,
{
    use axum::response::IntoResponse;
    let Ok(request) = serde_json::from_slice(&body) else {
        return crate::error::bad_window_request();
    };
    match state.service.calculate(request, headers.access, headers.resume, product).await {
        Ok(response @ astral_calculator::application::window_calculation::WindowResponse::Progress { .. }) => {
            let path = match product {
                astral_calculator::application::window_calculation::WindowProduct::Natal => "/v1/internal/calculations/natal",
                astral_calculator::application::window_calculation::WindowProduct::Simplified => "/v1/internal/calculations/natal/simplified",
            };
            let mut body = serde_json::to_value(response).expect("window response is serializable");
            body["resume_instruction"] = serde_json::json!({
                "method": "POST", "path": path, "body": "unchanged",
                "headers": ["idempotency-key", "x-window-resume-secret", "x-window-resume"],
                "resume_header_value": "true"
            });
            (StatusCode::ACCEPTED, axum::Json(body)).into_response()
        }
        Ok(response) => (StatusCode::OK, axum::Json(response)).into_response(),
        Err(error) => crate::error::window_error(error),
    }
}

async fn window_timeout(
    axum::extract::State(config): axum::extract::State<crate::config::AppConfig>,
    request: axum::http::Request<axum::body::Body>,
    next: axum::middleware::Next,
) -> axum::response::Response {
    tokio::time::timeout(
        Duration::from_millis(config.request_timeout_ms),
        next.run(request),
    )
    .await
    .unwrap_or_else(|_| {
        crate::error::window_error(
            astral_calculator::application::window_calculation::WindowError::Timeout,
        )
    })
}
