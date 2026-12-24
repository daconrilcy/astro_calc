use astral_llm_application::{supports_integration_service, IntegrationJobValidator};
use astral_llm_domain::{
    integration::{IntegrationService, JobStatus},
    GenerationErrorCode,
};
use astral_llm_infra::{
    canonical_json_hash::{canonical_json_hash, job_logical_payload},
    JobRecord, NewJobRecord,
};
use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::api_error::error_response;
use crate::state::AppState;

mod access;
mod catalog;
use access::{job_identity, legacy_identity, JobIdentity};
use catalog::{
    service_api_surface, service_catalog_item, service_contracts, service_mapping_notes,
    service_schema_links, service_validation_notes,
};

#[derive(Debug, Deserialize)]
pub struct ServicesQuery {
    #[serde(default)]
    include: Option<String>,
}

pub async fn list_services(
    State(state): State<AppState>,
    Query(query): Query<ServicesQuery>,
) -> impl IntoResponse {
    let include_planned = query.include.as_deref() == Some("planned");
    let services = state
        .use_case
        .catalog()
        .list_integration_services(include_planned)
        .into_iter()
        .map(service_catalog_item)
        .collect::<Vec<_>>();
    Json(json!({ "services": services }))
}

pub async fn get_service_contract(
    State(state): State<AppState>,
    axum::extract::Path(service_code): axum::extract::Path<String>,
) -> Response {
    let Some(service) = state.use_case.catalog().integration_service(&service_code) else {
        return error_response(
            StatusCode::NOT_FOUND,
            "SERVICE_NOT_FOUND",
            format!("unknown service_code: {service_code}"),
            None,
        );
    };

    Json(json!({
        "service_code": service.service_code,
        "profile_code": service.profile_code,
        "api_surface": service_api_surface(service),
        "contracts": service_contracts(service),
        "schema_links": service_schema_links(service),
        "example_request": service.example_request_json,
        "mapping_notes": service_mapping_notes(service),
        "validation_notes": service_validation_notes(service),
    }))
    .into_response()
}

pub async fn submit_job(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> Response {
    let Some(jobs) = state.job_persistence.as_ref() else {
        return error_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "SERVICE_UNAVAILABLE",
            "job persistence requires ASTRAL_LLM_ENABLE_PERSISTENCE=true",
            None,
        );
    };
    if let Err(err) = jobs.purge_expired_terminal_jobs().await {
        tracing::warn!(error = %err, "expired integration job purge failed before submit");
    }

    let service_code = body
        .get("service_code")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if service_code.is_empty() {
        return error_response(
            StatusCode::BAD_REQUEST,
            "INVALID_INPUT",
            "service_code is required",
            None,
        );
    }

    let Some(service) = state.use_case.catalog().integration_service(&service_code) else {
        return error_response(
            StatusCode::NOT_FOUND,
            "SERVICE_NOT_FOUND",
            format!("unknown service_code: {service_code}"),
            None,
        );
    };

    if !service.availability.is_submittable() {
        return error_response(
            StatusCode::NOT_FOUND,
            "SERVICE_NOT_FOUND",
            format!("service not available for submission: {service_code}"),
            Some(json!({ "availability": service.availability.as_str() })),
        );
    }
    if !service_has_v1_orchestrator(service) {
        return error_response(
            StatusCode::NOT_IMPLEMENTED,
            "SERVICE_NOT_IMPLEMENTED",
            format!("service orchestration is not implemented: {service_code}"),
            Some(json!({ "service_code": service.service_code })),
        );
    }

    let (protected, idempotency_key, tenant_id, api_key_id, resume_secret_hash) =
        match submission_identity(&headers, &state, service, &body) {
            Ok(identity) => identity,
            Err(response) => return response,
        };
    let logical = job_logical_payload(&body);
    let idempotency_payload_hash = canonical_json_hash(&logical);
    let request_payload_hash = canonical_json_hash(&body);

    let fallback_validator = IntegrationJobValidator::new();
    let validator = state
        .integration_job_validator
        .as_ref()
        .map(|v| v.as_ref())
        .unwrap_or(&fallback_validator);

    let validated = match validator.validate_job(&body, service) {
        Ok(v) => v,
        Err(err) => {
            let detail = err.detail();
            let status = if detail.code == GenerationErrorCode::SchemaValidationFailed {
                StatusCode::UNPROCESSABLE_ENTITY
            } else {
                StatusCode::BAD_REQUEST
            };
            return error_response(
                status,
                if status == StatusCode::UNPROCESSABLE_ENTITY {
                    "PAYLOAD_VALIDATION_FAILED"
                } else {
                    detail.code.as_str()
                },
                detail.message.clone(),
                detail.details.clone(),
            );
        }
    };

    let run_id = Uuid::new_v4();
    let expires_at = calculate_job_expires_at(Utc::now(), state.config.idempotency_ttl_hours);
    let new_job = NewJobRecord {
        run_id,
        service_code: validated.service_code.clone(),
        tenant_id: tenant_id.clone(),
        api_key_id: api_key_id.clone(),
        user_id: None,
        resume_secret_hash,
        idempotency_key: idempotency_key.clone(),
        idempotency_payload_hash,
        request_payload_hash,
        request_json: body,
        expires_at: Some(expires_at),
        max_attempts: 3,
    };

    job_claim_response(
        jobs.claim_idempotent_insert(&new_job).await,
        &validated.service_code,
        protected,
    )
}

fn job_claim_response(
    claim: Result<astral_llm_infra::IdempotentJobClaim, sqlx::Error>,
    service_code: &str,
    protected: bool,
) -> Response {
    match claim {
        Ok(astral_llm_infra::IdempotentJobClaim::Inserted { run_id }) => job_accepted_response(
            run_id,
            service_code,
            JobStatus::Queued,
            None,
            protected,
            None,
        ),
        Ok(astral_llm_infra::IdempotentJobClaim::Replay(record)) => job_replay_response(&record),
        Ok(astral_llm_infra::IdempotentJobClaim::InProgress {
            run_id,
            status,
            progress,
        }) => job_accepted_response(
            run_id,
            service_code,
            status,
            Some(2_000),
            protected,
            progress,
        ),
        Ok(astral_llm_infra::IdempotentJobClaim::Conflict {
            existing_service_code,
        }) => error_response(
            StatusCode::CONFLICT,
            "IDEMPOTENCY_CONFLICT",
            "Idempotency-Key already used for a different service or payload",
            Some(json!({ "existing_service_code": existing_service_code })),
        ),
        Ok(astral_llm_infra::IdempotentJobClaim::ApiKeyMismatch { .. }) => error_response(
            StatusCode::CONFLICT,
            "IDEMPOTENCY_CONFLICT",
            "Idempotency-Key already used by a different API key",
            None,
        ),
        Ok(astral_llm_infra::IdempotentJobClaim::PayloadMismatch { .. }) => error_response(
            StatusCode::CONFLICT,
            "IDEMPOTENCY_CONFLICT",
            "Idempotency-Key already used with a different payload",
            None,
        ),
        Err(err) => {
            tracing::error!(error = %err, "job insert failed");
            error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "SERVICE_UNAVAILABLE",
                "failed to persist job",
                None,
            )
        }
    }
}

fn submission_identity(
    headers: &HeaderMap,
    state: &AppState,
    service: &IntegrationService,
    body: &serde_json::Value,
) -> Result<(bool, String, String, String, Option<String>), Response> {
    let protected = service.service_request_contract == "integration_job_request_v2";
    if protected
        && body.get("contract_version").and_then(|v| v.as_str())
            != Some("integration_job_request_v2")
    {
        return Err(error_response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "CONTRACT_MIGRATION_REQUIRED",
            "Use integration_job_request_v2 for calculation services",
            None,
        ));
    }
    let identity = if protected {
        match job_identity(headers, state) {
            Ok(identity) => Some(identity),
            Err(response) => return Err(response),
        }
    } else {
        None
    };
    let idempotency_key = if protected {
        match access::idempotency_key(&headers) {
            Ok(key) => key,
            Err(response) => return Err(response),
        }
    } else {
        let key = headers
            .get("idempotency-key")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        if state.config.requires_strict_persistence() && key.is_none() {
            return Err(error_response(
                StatusCode::BAD_REQUEST,
                "IDEMPOTENCY_KEY_REQUIRED",
                "Idempotency-Key header is required",
                None,
            ));
        }
        key.unwrap_or_else(|| Uuid::new_v4().to_string())
    };
    let (tenant_id, api_key_id, resume_secret_hash) = match identity {
        Some(JobIdentity {
            tenant_id,
            api_key_id,
            resume_secret_hash,
        }) => (tenant_id, api_key_id, Some(resume_secret_hash)),
        None => {
            let (tenant, key) = legacy_identity(headers, state);
            (tenant, key, None)
        }
    };
    Ok((
        protected,
        idempotency_key,
        tenant_id,
        api_key_id,
        resume_secret_hash,
    ))
}

pub async fn get_job_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(run_id): axum::extract::Path<String>,
) -> Response {
    let Some(jobs) = state.job_persistence.as_ref() else {
        return error_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "SERVICE_UNAVAILABLE",
            "job persistence requires ASTRAL_LLM_ENABLE_PERSISTENCE=true",
            None,
        );
    };
    if let Err(err) = jobs.purge_expired_terminal_jobs().await {
        tracing::warn!(error = %err, "expired integration job purge failed before status lookup");
    }

    let run_uuid = match Uuid::parse_str(&run_id) {
        Ok(id) => id,
        Err(_) => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "INVALID_INPUT",
                "run_id must be a UUID",
                None,
            );
        }
    };

    let record = match load_job(jobs, &headers, &state, run_uuid).await {
        Ok(record) => record,
        Err(response) => return response,
    };

    if let Some(expires) = record.expires_at {
        if expires < Utc::now() && record.status.is_terminal() {
            return error_response(
                StatusCode::NOT_FOUND,
                "JOB_NOT_FOUND",
                "job expired and was purged",
                Some(json!({ "run_id": run_id })),
            );
        }
    }

    Json(job_status_body(&record)).into_response()
}

async fn load_job(
    jobs: &astral_llm_infra::JobPersistence,
    headers: &HeaderMap,
    state: &AppState,
    run_uuid: Uuid,
) -> Result<JobRecord, Response> {
    let (tenant_id, api_key_id, secret_hash) = match job_identity(headers, state) {
        Ok(identity) => (
            identity.tenant_id,
            identity.api_key_id,
            Some(identity.resume_secret_hash),
        ),
        Err(_) => {
            let (tenant, key) = legacy_identity(headers, state);
            (tenant, key, None)
        }
    };
    match jobs
        .get_job_by_run_id(&tenant_id, &api_key_id, secret_hash.as_deref(), run_uuid)
        .await
    {
        Ok(Some(record)) => Ok(record),
        Ok(None) => Err(error_response(
            StatusCode::NOT_FOUND,
            "JOB_NOT_FOUND",
            "no job for this run_id",
            Some(json!({ "run_id": run_uuid })),
        )),
        Err(err) => {
            tracing::error!(error = %err, "job lookup failed");
            Err(error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "JOB_LOOKUP_FAILED",
                "failed to load job",
                None,
            ))
        }
    }
}

fn job_accepted_response(
    run_id: Uuid,
    service_code: &str,
    status: JobStatus,
    poll_after_ms: Option<u64>,
    protected: bool,
    progress: Option<serde_json::Value>,
) -> Response {
    let mut body = json!({
        "run_id": run_id.to_string(),
        "status": status.as_str(),
        "service_code": service_code,
        "poll_url": format!("/v1/jobs/{run_id}"),
    });
    if protected {
        body["contract_version"] = json!("integration_job_response_v2");
        if let Some(progress) = progress {
            body["progress"] = progress;
        }
    }
    if let Some(ms) = poll_after_ms {
        body["poll_after_ms"] = json!(ms);
    }
    (StatusCode::ACCEPTED, Json(body)).into_response()
}

fn job_replay_response(record: &JobRecord) -> Response {
    let mut body = json!({
        "run_id": record.run_id.to_string(),
        "status": record.status.as_str(),
        "service_code": record.service_code,
        "poll_url": format!("/v1/jobs/{}", record.run_id),
    });
    if record.resume_secret_hash.is_some() {
        body["contract_version"] = json!("integration_job_response_v2");
    }
    if record.status == JobStatus::Completed {
        if let Some(result) = &record.result_json {
            body["result"] = result.clone();
            if let Some(token_usage) = result.get("token_usage") {
                body["token_usage"] = token_usage.clone();
            }
        }
        return (StatusCode::OK, Json(body)).into_response();
    }
    (StatusCode::ACCEPTED, Json(body)).into_response()
}

fn job_status_body(record: &JobRecord) -> serde_json::Value {
    let mut body = json!({
        "run_id": record.run_id.to_string(),
        "service_code": record.service_code,
        "status": record.status.as_str(),
        "submitted_at": record.submitted_at.to_rfc3339(),
        "started_at": record.started_at.map(|t| t.to_rfc3339()),
        "completed_at": record.completed_at.map(|t| t.to_rfc3339()),
        "poll_after_ms": poll_after_ms_for_status(record.status),
    });
    if record.resume_secret_hash.is_some() {
        body["contract_version"] = json!("integration_job_status_v2");
        if let Some(progress) = &record.progress_json {
            body["progress"] = progress.clone();
        }
    }
    if record.status == JobStatus::Completed {
        if let Some(result) = &record.result_json {
            body["result"] = result.clone();
            if let Some(token_usage) = result.get("token_usage") {
                body["token_usage"] = token_usage.clone();
            }
        }
    }
    if let Some(error) = &record.error_json {
        body["error"] = error.clone();
    }
    body
}

fn poll_after_ms_for_status(status: JobStatus) -> u64 {
    match status {
        JobStatus::Queued => 2_000,
        JobStatus::Running => 3_000,
        _ => 0,
    }
}

pub fn calculate_job_expires_at(now: DateTime<Utc>, ttl_hours: i64) -> DateTime<Utc> {
    now + Duration::hours(ttl_hours.max(1))
}

pub fn service_has_v1_orchestrator(service: &IntegrationService) -> bool {
    supports_integration_service(service)
}
