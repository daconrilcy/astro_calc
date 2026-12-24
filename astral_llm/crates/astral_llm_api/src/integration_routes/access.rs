use astral_llm_infra::canonical_json_hash::job_secret_hash;
use axum::http::{HeaderMap, StatusCode};

use crate::{
    api_error::error_response,
    auth::{authenticated_key_id, unique_header},
    rate_limit::rate_limit_key_id_from_headers,
    state::AppState,
};

pub(super) struct JobIdentity {
    pub tenant_id: String,
    pub api_key_id: String,
    pub resume_secret_hash: String,
}

pub(super) fn job_identity(
    headers: &HeaderMap,
    state: &AppState,
) -> Result<JobIdentity, axum::response::Response> {
    let api_key_id =
        authenticated_key_id(headers, state).ok_or_else(crate::api_error::unauthorized)?;
    let tenant = single_text(headers, "x-tenant-id")
        .filter(|s| graphic(s) && !s.contains(','))
        .ok_or_else(|| invalid_header("X-Tenant-Id"))?;
    let secret = single_text(headers, "x-window-resume-secret")
        .filter(|s| {
            (32..=128).contains(&s.len())
                && s.len() % 2 == 0
                && s.bytes().all(|b| b.is_ascii_hexdigit())
        })
        .ok_or_else(crate::api_error::unauthorized)?;
    Ok(JobIdentity {
        tenant_id: tenant.into(),
        api_key_id,
        resume_secret_hash: job_secret_hash(secret),
    })
}

pub(super) fn idempotency_key(headers: &HeaderMap) -> Result<String, axum::response::Response> {
    single_text(headers, "idempotency-key")
        .filter(|s| (1..=128).contains(&s.len()) && graphic(s) && !s.contains(','))
        .map(str::to_owned)
        .ok_or_else(|| invalid_header("Idempotency-Key"))
}

fn single_text<'a>(headers: &'a HeaderMap, name: &'static str) -> Option<&'a str> {
    unique_header(headers, name)??.to_str().ok()
}

fn graphic(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_graphic())
}

fn invalid_header(name: &str) -> axum::response::Response {
    error_response(
        StatusCode::BAD_REQUEST,
        "INVALID_INPUT",
        format!("Invalid or missing {name} header"),
        None,
    )
}

pub(super) fn legacy_identity(headers: &HeaderMap, state: &AppState) -> (String, String) {
    let tenant = headers
        .get("x-tenant-id")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("default")
        .to_owned();
    let key = rate_limit_key_id_from_headers(headers, state);
    let key = if key == "key:anonymous" && !state.config.requires_auth() {
        "key:dev-local".into()
    } else {
        key
    };
    (tenant, key)
}
