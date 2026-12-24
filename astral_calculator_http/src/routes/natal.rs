//! Candidate natal adapters share validation, identity and window progression.

use astral_calculator::{
    application::window_calculation::{WindowProduct, WindowResponse},
    domain::{CandidateBirth, CandidateRequest, CivilPrecision},
    features::natal::application::natal_calculation_service::CandidateProjectionOptions,
};
use axum::{
    body::Bytes,
    extract::{Extension, State},
    http::{HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::candidate;
use crate::{auth::CandidateAuth, error, state::CandidateHttpState};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NatalRequest {
    request_contract_version: String,
    calculation_type: String,
    request: CandidateRequest<CandidateBirth>,
    projection_level: Option<String>,
    language_code: Option<String>,
    location_label: Option<String>,
}

#[derive(Serialize)]
struct Versioned<T> {
    response_contract_version: &'static str,
    #[serde(flatten)]
    response: T,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Product {
    Natal,
    Simplified,
    Facts,
}

impl Product {
    fn request_schema(self) -> &'static str {
        match self {
            Self::Simplified => "astro_simplified_natal_request_v2",
            _ => "astro_engine_request_v2",
        }
    }

    fn window(self) -> WindowProduct {
        match self {
            Self::Simplified => WindowProduct::Simplified,
            _ => WindowProduct::Natal,
        }
    }

    fn code(self) -> &'static str {
        match self {
            Self::Natal => "natal",
            Self::Simplified => "simplified",
            Self::Facts => "facts",
        }
    }
}

pub(super) async fn natal(
    State(state): State<CandidateHttpState>,
    Extension(auth): Extension<CandidateAuth>,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    calculate(state, auth, uri, headers, body, Product::Natal).await
}

pub(super) async fn simplified(
    State(state): State<CandidateHttpState>,
    Extension(auth): Extension<CandidateAuth>,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    calculate(state, auth, uri, headers, body, Product::Simplified).await
}

pub(super) async fn facts(
    State(state): State<CandidateHttpState>,
    Extension(auth): Extension<CandidateAuth>,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    calculate(state, auth, uri, headers, body, Product::Facts).await
}

async fn calculate(
    state: CandidateHttpState,
    auth: CandidateAuth,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
    product: Product,
) -> Response {
    let envelope: NatalRequest = match candidate::parse(&state, &body, product.request_schema()) {
        Ok(request) => request,
        Err(response) => return response,
    };
    if envelope.calculation_type != "natal" {
        return candidate::unsupported_synastry();
    }
    debug_assert_eq!(envelope.request_contract_version, product.request_schema());
    if !matches!(
        envelope.request.input.precision,
        CivilPrecision::Exact { .. }
    ) {
        let binding = astral_calculator::application::window_calculation::hash_window_credential(
            "candidate-envelope-v2",
            &json!({
                "version": envelope.request_contract_version,
                "type": envelope.calculation_type,
                "product": product.code(),
                "projection_level": envelope.projection_level.as_deref().unwrap_or("standard"),
                "language_code": envelope.language_code.as_deref().unwrap_or("fr"),
                "location_label": envelope.location_label,
            })
            .to_string(),
        );
        return window(
            &state,
            &headers,
            uri.path(),
            envelope.request,
            product,
            &binding,
        )
        .await;
    }
    let key = match candidate::idempotency(&headers) {
        Ok(key) => key,
        Err(response) => return response,
    };
    let options = CandidateProjectionOptions {
        client_scope: auth.scope.clone(),
        product_code: "basic".into(),
        language_code: envelope.language_code.unwrap_or_else(|| "fr".into()),
        client_idempotency_key: key,
    };
    let app = state.app.clone();
    let work = async move {
        match product {
            Product::Natal => {
                let result = app
                    .service
                    .calculate_natal_candidate(
                        envelope.request,
                        options,
                        envelope.projection_level.as_deref().unwrap_or("standard"),
                        envelope.location_label.as_deref(),
                    )
                    .await;
                result.map(|response| {
                    serde_json::to_value(Versioned {
                        response_contract_version: "astro_engine_response_v2",
                        response,
                    })
                })
            }
            Product::Simplified => {
                let result = app
                    .service
                    .calculate_simplified_candidate(envelope.request, options)
                    .await;
                result.map(|response| {
                    serde_json::to_value(Versioned {
                        response_contract_version: "astro_simplified_natal_response_v2",
                        response,
                    })
                })
            }
            Product::Facts => {
                let result = app
                    .service
                    .calculate_natal_candidate_facts(envelope.request, options)
                    .await;
                result.map(serde_json::to_value)
            }
        }
    };
    let result = match candidate::admitted(&state, Some(&auth.scope), work).await {
        Ok(result) => result,
        Err(response) => return response,
    };
    match result {
        Ok(Ok(value)) => {
            let schema = match product {
                Product::Natal => "astro_engine_response_v2",
                Product::Simplified => "astro_simplified_natal_response_v2",
                Product::Facts => "natal_facts_v1",
            };
            candidate::output(&state, schema, &value)
        }
        Ok(Err(_)) => error::internal_error("Response serialization failed."),
        Err(err) => error::candidate_runtime_error(err),
    }
}

async fn window(
    state: &CandidateHttpState,
    headers: &HeaderMap,
    path: &str,
    request: CandidateRequest<CandidateBirth>,
    product: Product,
    binding: &str,
) -> Response {
    let headers = match crate::auth::window_headers(&state.app.config, headers) {
        Ok(headers) => headers,
        Err(response) => return response,
    };
    match state
        .windows
        .calculate_bound(
            request,
            headers.access,
            headers.resume,
            product.window(),
            Some(binding),
        )
        .await
    {
        Ok(WindowResponse::Progress {
            cursor,
            total,
            resume,
        }) => {
            let body = json!({
                "contract_version": "calculation_progress_v1",
                "status": "progress", "cursor": cursor, "total": total, "resume": resume,
                "resume_instruction": {
                    "method": "POST", "path": path, "body": "unchanged",
                    "headers": ["idempotency-key", "x-window-resume-secret", "x-window-resume"],
                    "resume_header_value": "true"
                }
            });
            let validation = candidate::output(state, "calculation_progress_v1", &body);
            if validation.status() != StatusCode::OK {
                return validation;
            }
            (StatusCode::ACCEPTED, Json(body)).into_response()
        }
        Ok(WindowResponse::Complete { result }) => {
            let version = match product {
                Product::Simplified => "astro_simplified_natal_response_v2",
                _ => "astro_engine_response_v2",
            };
            candidate::output(
                state,
                version,
                &json!({
                    "response_contract_version": version, "status": "complete", "result": result
                }),
            )
        }
        Err(err) => error::window_error(err),
    }
}
