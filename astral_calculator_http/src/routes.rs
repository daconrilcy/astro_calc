//! Definit les routes HTTP du calculateur et les handlers associes.
//! Ce module orchestre la validation des entrees, les appels au runtime et la
//! mise en forme des reponses pour les routes publiques et internes.

use astral_calculator::astrology::ephemeris::SwissEphemerisEngine;
use astral_calculator::bootstrap::db::connect_from_env;
use astral_calculator::bootstrap::env::{ephemeris_path_from_env, runtime_options_from_env};
use astral_calculator::runtime::build_runtime_service;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use serde_json::{json, Value};
use tokio::net::TcpListener;

use crate::app::build_app;
use crate::config::AppConfig;
use crate::error::{self, service_not_ready};
use crate::reference_status::{
    check_reference_status, database_ready, ensure_ready, is_ready, readiness_report,
    reference_check_details,
};
use crate::schema_registry::{openapi_bytes, SchemaRegistry};
use crate::state::AppState;

mod candidate;
mod horoscope;
mod natal;

pub(crate) use candidate::router as candidate_router;

pub(crate) const CALCULATION_PREFIXES: [&str; 2] =
    ["/v1/internal/calculations", "/v1/calculations"];

pub(crate) fn candidate_public_router(state: crate::state::CandidateHttpState) -> Router {
    let app = state.app.clone();
    let public = Router::new()
        .route("/health", get(health_live))
        .route("/health/live", get(health_live))
        .route("/v1/schemas/{version}", get(get_schema))
        .route("/openapi.yaml", get(openapi_spec))
        .with_state(app.clone());
    let probes = Router::new()
        .route("/health/ready", get(candidate_ready))
        .route("/v1/contracts", get(candidate_contracts))
        .route("/v1/reference/status", get(candidate_reference_status))
        .with_state(state);
    public
        .merge(probes)
        .layer(axum::middleware::from_fn_with_state(
            app,
            crate::auth::require_api_key,
        ))
}

/// Construit le routeur des contrats courants.
pub fn router(state: AppState) -> Router {
    build_app(state)
}

/// Renvoie un indicateur de sante minimale du service HTTP.
async fn health_live() -> impl IntoResponse {
    Json(json!({
        "status": "ok",
        "service": "astral_calculator_http"
    }))
}

/// Verifie si la base et les references sont suffisamment saines pour servir.
async fn health_ready(State(state): State<AppState>) -> Response {
    let db_ok = database_ready(&state.pool).await;
    let status = check_reference_status(&state.pool).await;
    if !db_ok || !is_ready(&status) {
        let message = if !db_ok {
            "PostgreSQL is not reachable."
        } else {
            "Calculator is not ready."
        };
        return service_not_ready(message, readiness_report(db_ok, &status));
    }

    Json(json!({
        "status": "ready",
        "service": "astral_calculator_http"
    }))
    .into_response()
}

async fn candidate_contracts(State(state): State<crate::state::CandidateHttpState>) -> Response {
    let work = candidate_contracts_inner(state.app.clone());
    match candidate::admitted(&state, None, work).await {
        Ok(response) => response,
        Err(response) => response,
    }
}

async fn candidate_contracts_inner(state: AppState) -> Response {
    let capabilities = crate::reference_status::calculation_capabilities(&state.pool).await;
    Json(json!({
        "service": "astral_calculator_http",
        "surface": "internal_calculator_http",
        "canonical_calculation_base_path": "/v1/internal/calculations",
        "legacy_calculation_base_path": "/v1/calculations",
        "contracts": state.schema_registry.contract_links(),
        "openapi": "/openapi.yaml",
        "capabilities": capabilities
    }))
    .into_response()
}

async fn candidate_ready(State(state): State<crate::state::CandidateHttpState>) -> Response {
    let work = health_ready(State(state.app.clone()));
    match candidate::admitted(&state, None, work).await {
        Ok(response) => response,
        Err(response) => response,
    }
}

async fn candidate_reference_status(
    State(state): State<crate::state::CandidateHttpState>,
) -> Response {
    let work = candidate_reference_status_inner(state.app.clone());
    match candidate::admitted(&state, None, work).await {
        Ok(response) => response,
        Err(response) => response,
    }
}

async fn candidate_reference_status_inner(state: AppState) -> Response {
    let db_ok = database_ready(&state.pool).await;
    let status = check_reference_status(&state.pool).await;
    let capabilities = crate::reference_status::calculation_capabilities(&state.pool).await;
    Json(json!({"status": status.status, "database": db_ok,
        "checks": reference_check_details(&status), "capabilities": capabilities}))
    .into_response()
}

/// Renvoie le schema JSON correspondant a une version donnee.
async fn get_schema(
    State(state): State<AppState>,
    Path(version): Path<String>,
) -> Result<Json<Value>, Response> {
    state
        .schema_registry
        .get(&version)
        .cloned()
        .map(Json)
        .ok_or_else(|| {
            error::error_response(
                StatusCode::NOT_FOUND,
                "UNSUPPORTED_CONTRACT_VERSION",
                format!("Unknown schema version: {version}"),
                None,
            )
        })
}

/// Sert le fichier OpenAPI stocke sur disque en respectant le repertoire autorise.
async fn openapi_spec(State(state): State<AppState>) -> Result<Response, Response> {
    let bytes =
        openapi_bytes(&state.config.openapi_path, &state.config.schemas_dir).map_err(|err| {
            error::error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL_ERROR",
                err,
                None,
            )
        })?;
    Ok((
        StatusCode::OK,
        [("content-type", "application/yaml")],
        bytes,
    )
        .into_response())
}

/// Demarre le serveur HTTP apres avoir prepare la base, le runtime et les schemas.
pub async fn serve(config: AppConfig) -> Result<(), Box<dyn std::error::Error>> {
    config.validate()?;

    let pool = connect_from_env().await?;
    ensure_ready(&pool)
        .await
        .map_err(|report| format!("Calculator reference not ready: {report}"))?;
    let ephemeris = SwissEphemerisEngine::new(ephemeris_path_from_env());
    let service = build_runtime_service(pool.clone(), ephemeris, runtime_options_from_env());
    let schema_registry = SchemaRegistry::from_dir(&config.schemas_dir)
        .map_err(|err| format!("schema bootstrap: {err}"))?;

    let state = AppState {
        config: config.clone(),
        pool,
        service: std::sync::Arc::new(service),
        schema_registry: std::sync::Arc::new(schema_registry),
    };

    let app = build_app(state);
    let listener = TcpListener::bind(config.bind_addr).await?;
    tracing::info!(addr = %config.bind_addr, "astral_calculator_http listening");
    axum::serve(listener, app).await?;
    Ok(())
}
