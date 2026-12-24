//! Strict transport and shared validation for the isolated candidate router.

use axum::{
    body::Bytes,
    extract::{Extension, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};

use crate::{auth::CandidateAuth, error, state::CandidateHttpState};

pub(crate) fn router(state: CandidateHttpState) -> Router {
    let config = state.app.config.clone();
    let mut routes = Router::new().route(
        &format!("{}/natal/facts", super::CALCULATION_PREFIXES[0]),
        post(super::natal::facts),
    );
    for prefix in super::CALCULATION_PREFIXES {
        routes = routes
            .route(&format!("{prefix}/validate"), post(validate))
            .route(&format!("{prefix}/natal"), post(super::natal::natal))
            .route(
                &format!("{prefix}/natal/simplified"),
                post(super::natal::simplified),
            )
            .route(
                &format!("{prefix}/horoscope/daily-natal"),
                post(super::horoscope::daily),
            )
            .route(
                &format!("{prefix}/horoscope/period/natal"),
                post(super::horoscope::period),
            );
    }
    routes
        .with_state(state)
        .layer(axum::middleware::from_fn_with_state(
            config,
            crate::auth::candidate_auth,
        ))
}

pub(super) fn parse<T: DeserializeOwned>(
    state: &CandidateHttpState,
    body: &[u8],
    schema: &str,
) -> Result<T, Response> {
    let value: Value = serde_json::from_slice(body).map_err(|_| error::bad_window_request())?;
    check(state, &value, schema)?;
    serde_json::from_slice(body).map_err(|_| error::bad_window_request())
}

fn check(state: &CandidateHttpState, value: &Value, schema: &str) -> Result<(), Response> {
    let version = value
        .get("request_contract_version")
        .or_else(|| value.get("contract_version"))
        .and_then(Value::as_str);
    if version.is_some_and(|v| {
        v.ends_with("_v1")
            || v.ends_with("_v14")
            || matches!(
                v,
                "horoscope_calculation_request" | "horoscope_period_calculation_request"
            )
    }) {
        return Err(error::error_response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "CONTRACT_MIGRATION_REQUIRED",
            "Submit the version 2 contract with an explicit astrology profile.",
            None,
        ));
    }
    state
        .app
        .schema_registry
        .validate(schema, value)
        .map_err(|_| {
            error::error_response(
                StatusCode::BAD_REQUEST,
                "INVALID_REQUEST_STRUCTURE",
                "Request does not match the selected contract.",
                Some(json!({"schema": schema})),
            )
        })
}

pub(super) fn output(
    state: &CandidateHttpState,
    schema: &str,
    value: &impl serde::Serialize,
) -> Response {
    let Ok(value) = serde_json::to_value(value) else {
        return error::internal_error("Response serialization failed.");
    };
    let paths = state.app.schema_registry.validation_paths(schema, &value);
    if !paths.is_empty() {
        tracing::error!(schema, ?paths, "candidate response violates contract");
        return error::internal_error("Response violates its contract.");
    }
    Json(value).into_response()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Validate {
    schema_version: String,
    payload: Value,
}

async fn validate(
    State(state): State<CandidateHttpState>,
    Extension(auth): Extension<CandidateAuth>,
    body: Bytes,
) -> Response {
    let Ok(body) = serde_json::from_slice::<Validate>(&body) else {
        return error::bad_window_request();
    };
    if retired_schema(&body.schema_version) {
        return error::error_response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "CONTRACT_MIGRATION_REQUIRED",
            "Submit the version 2 contract with an explicit astrology profile.",
            None,
        );
    }
    if let Err(response) = check(&state, &body.payload, &body.schema_version) {
        return response;
    }
    if body.payload["calculation_type"] == "synastry" {
        return unsupported_synastry();
    }
    let result = validate_capability(&state, &body, auth.scope).await;
    match result {
        Ok(()) => Json(json!({"valid": true})).into_response(),
        Err(response) => response,
    }
}

fn retired_schema(schema: &str) -> bool {
    matches!(
        schema,
        "astro_engine_request_v1"
            | "astro_engine_response_v1"
            | "astro_simplified_natal_request_v1"
            | "astro_simplified_natal_response_v1"
            | "horoscope_calculation_request"
            | "horoscope_calculation_response"
            | "horoscope_period_calculation_request"
            | "horoscope_period_calculation_response"
    )
}

async fn validate_capability(
    state: &CandidateHttpState,
    body: &Validate,
    scope: String,
) -> Result<(), Response> {
    use astral_calculator::astrology::ephemeris::{EphemerisEngine, SwissEphemerisEngine};
    use astral_calculator::domain::{CandidateBirth, CandidateRequest};
    use astral_calculator::infra::db::reference_repository::ReferenceRepository;

    let repository = ReferenceRepository::new(state.app.pool.clone());
    match body.schema_version.as_str() {
        "astro_engine_request_v2" | "astro_simplified_natal_request_v2" => {
            let request: CandidateRequest<CandidateBirth> =
                serde_json::from_value(body.payload["request"].clone())
                    .map_err(|_| error::bad_window_request())?;
            if body.schema_version == "astro_engine_request_v2"
                && matches!(
                    request.input.precision,
                    astral_calculator::domain::CivilPrecision::Exact { .. }
                )
                && request.input.location.is_none()
            {
                return Err(error::candidate_runtime_error(
                    astral_calculator::runtime::RuntimeError::InvalidEngineRequest(
                        "full natal calculation requires a location".into(),
                    ),
                ));
            }
            let prepared = request
                .prepare_natal_snapshot(&repository)
                .await
                .map_err(error::candidate_runtime_error)?;
            repository
                .zodiacal_reference_system_id_by_key(
                    &request.input.systems.zodiacal_reference_system,
                )
                .await
                .map_err(error::candidate_runtime_error)?;
            repository
                .coordinate_reference_system_id_by_key(
                    &request.input.systems.coordinate_reference_system,
                )
                .await
                .map_err(error::candidate_runtime_error)?;
            let house = validated_house(&repository, &request.input.systems.house_system)
                .await
                .map_err(error::candidate_runtime_error)?;
            let objects = repository
                .active_chart_objects(request.selection.reference_version_id)
                .await
                .map_err(error::candidate_runtime_error)?;
            let bodies: Vec<_> = objects.iter().filter_map(|object| object.swe_id).collect();
            let precision = prepared.precision;
            let civil_precision = request.input.precision.clone();
            let max_window = prepared.profile.profile.max_civil_window_seconds;
            let location = request.input.location.clone();
            let path = astral_calculator::bootstrap::env::ephemeris_path_from_env();
            let check = admitted(state, Some(&scope), async move {
                tokio::task::spawn_blocking(move || {
                    let window = astral_calculator::shared::time::resolve_prepared_window(
                        precision.exact_utc,
                        precision.civil_window.as_ref(),
                        precision.timezone.as_deref(),
                        &civil_precision,
                        max_window,
                    )
                    .map_err(|_| {
                        astral_calculator::runtime::RuntimeError::InvalidEngineRequest(
                            "invalid approximate civil interval".into(),
                        )
                    })?;
                    let engine = SwissEphemerisEngine::new(path);
                    for segment in window.segments() {
                        for instant in [segment.start, segment.end - chrono::Duration::seconds(1)] {
                            EphemerisEngine::geocentric_samples(&engine, instant, &bodies)?;
                            if let Some(location) = &location {
                                engine.check_house_geometry(
                                    instant,
                                    location.latitude_deg,
                                    location.longitude_deg,
                                    &house.calculation_engine_code,
                                )?;
                            }
                        }
                    }
                    Ok(())
                })
                .await
                .map_err(|_| error::internal_error("Capability probe failed."))
            })
            .await?;
            let check = check?;
            check.map_err(error::candidate_runtime_error)
        }
        "horoscope_calculation_request_v2" | "horoscope_period_calculation_request_v2" => {
            super::horoscope::validate(state, &body.schema_version, body.payload.clone(), scope)
                .await
        }
        _ => Err(error::error_response(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST_STRUCTURE",
            "Select a supported request contract.",
            None,
        )),
    }
}

async fn validated_house(
    repository: &astral_calculator::infra::db::reference_repository::ReferenceRepository,
    code: &str,
) -> Result<astral_calculator::domain::HouseSystem, astral_calculator::runtime::RuntimeError> {
    let id = repository.house_system_id_by_code(code).await?;
    let house = repository.house_system(id).await?;
    astral_calculator::astrology::validation::validate_system_codes(
        "tropical",
        "geocentric",
        &house.calculation_engine_code,
    )?;
    Ok(house)
}

pub(super) fn unsupported_synastry() -> Response {
    error::error_response(
        StatusCode::UNPROCESSABLE_ENTITY,
        "CALCULATION_TYPE_UNSUPPORTED",
        "Synastry is recognized but is not available.",
        Some(json!({"field": "calculation_type"})),
    )
}

/// Keep admission held until the task exits, including after HTTP cancellation.
pub(super) async fn admitted<F, T>(
    state: &CandidateHttpState,
    scope: Option<&str>,
    work: F,
) -> Result<T, Response>
where
    F: std::future::Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    let permit = match scope {
        Some(scope) => Some(state.windows.acquire(scope).map_err(error::window_error)?),
        None => None,
    };
    let global = if permit.is_none() {
        Some(state.capacity.clone().try_acquire_owned().map_err(|_| {
            error::window_error(astral_calculator::application::ports::WindowError::GlobalQuota)
        })?)
    } else {
        None
    };
    tokio::spawn(async move {
        let _permit = (permit, global);
        work.await
    })
    .await
    .map_err(|_| error::internal_error("Calculation task failed."))
}

pub(super) fn idempotency(headers: &HeaderMap) -> Result<Option<String>, Response> {
    crate::auth::candidate_idempotency_key(headers)
}
