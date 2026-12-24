//! Candidate horoscope adapters use the same authenticated identity as natal.

use std::collections::HashMap;

use astral_calculator::{
    domain::CandidateSelection,
    features::horoscope::{HoroscopeCalculationRequest, HoroscopePeriodCalculationRequest},
};
use axum::{
    body::Bytes,
    extract::{Extension, State},
    response::Response,
};
use serde::Deserialize;

use super::candidate;
use crate::{auth::CandidateAuth, error, state::CandidateHttpState};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct HoroscopeRequest<T> {
    contract_version: String,
    selection: CandidateSelection,
    request: T,
    house_system: Option<String>,
    #[serde(default)]
    offsets: HashMap<String, i32>,
}

pub(super) async fn daily(
    State(state): State<CandidateHttpState>,
    Extension(auth): Extension<CandidateAuth>,
    body: Bytes,
) -> Response {
    let envelope: HoroscopeRequest<HoroscopeCalculationRequest> =
        match candidate::parse(&state, &body, "horoscope_calculation_request_v2") {
            Ok(request) => request,
            Err(response) => return response,
        };
    debug_assert_eq!(
        envelope.contract_version,
        "horoscope_calculation_request_v2"
    );
    let work = calculate_daily(state.app.clone(), envelope, auth.scope.clone());
    match candidate::admitted(&state, Some(&auth.scope), work).await {
        Ok(Ok(response)) => {
            candidate::output(&state, "horoscope_calculation_response_v2", &response)
        }
        Ok(Err(err)) => error::candidate_runtime_error(err),
        Err(response) => response,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PeriodRequest {
    contract_version: String,
    selection: CandidateSelection,
    request: HoroscopePeriodCalculationRequest,
    house_system: Option<String>,
}

pub(super) async fn period(
    State(state): State<CandidateHttpState>,
    Extension(auth): Extension<CandidateAuth>,
    body: Bytes,
) -> Response {
    let envelope: PeriodRequest =
        match candidate::parse(&state, &body, "horoscope_period_calculation_request_v2") {
            Ok(request) => request,
            Err(response) => return response,
        };
    debug_assert_eq!(
        envelope.contract_version,
        "horoscope_period_calculation_request_v2"
    );
    let work = calculate_period(state.app.clone(), envelope, auth.scope.clone());
    match candidate::admitted(&state, Some(&auth.scope), work).await {
        Ok(Ok(response)) => candidate::output(
            &state,
            "horoscope_period_calculation_response_v2",
            &response,
        ),
        Ok(Err(err)) => error::candidate_runtime_error(err),
        Err(response) => response,
    }
}

async fn calculate_daily(
    app: crate::state::AppState,
    mut envelope: HoroscopeRequest<HoroscopeCalculationRequest>,
    scope: String,
) -> Result<
    astral_calculator::features::horoscope::application::CandidateHoroscopeResponse<
        astral_calculator::features::horoscope::HoroscopeCalculationResponse,
    >,
    astral_calculator::runtime::RuntimeError,
> {
    envelope.request.house_system_code = envelope.house_system;
    app.service
        .calculate_candidate_daily(
            astral_calculator::domain::CandidateRequest {
                subject_label: None,
                selection: envelope.selection,
                input: envelope.request,
            },
            &envelope.offsets,
            &scope,
        )
        .await
}

async fn calculate_period(
    app: crate::state::AppState,
    envelope: PeriodRequest,
    scope: String,
) -> Result<
    astral_calculator::features::horoscope::application::CandidateHoroscopeResponse<
        astral_calculator::features::horoscope::HoroscopePeriodCalculationResponse,
    >,
    astral_calculator::runtime::RuntimeError,
> {
    app.service
        .calculate_candidate_period(
            astral_calculator::domain::CandidateRequest {
                subject_label: None,
                selection: envelope.selection,
                input: envelope.request,
            },
            &scope,
            envelope.house_system.as_deref(),
        )
        .await
}

pub(super) async fn validate(
    state: &CandidateHttpState,
    schema: &str,
    payload: serde_json::Value,
    scope: String,
) -> Result<(), Response> {
    let app = state.app.clone();
    let admission_scope = scope.clone();
    let daily = schema == "horoscope_calculation_request_v2";
    let work = async move {
        match daily {
            true => {
                let envelope =
                    serde_json::from_value(payload).map_err(|_| error::bad_window_request())?;
                calculate_daily(app, envelope, scope)
                    .await
                    .map(|_| ())
                    .map_err(error::candidate_runtime_error)
            }
            false => {
                let envelope =
                    serde_json::from_value(payload).map_err(|_| error::bad_window_request())?;
                calculate_period(app, envelope, scope)
                    .await
                    .map(|_| ())
                    .map_err(error::candidate_runtime_error)
            }
        }
    };
    candidate::admitted(state, Some(&admission_scope), work).await?
}
