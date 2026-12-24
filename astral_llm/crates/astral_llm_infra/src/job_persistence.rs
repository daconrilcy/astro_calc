use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use astral_llm_domain::integration::JobStatus;

#[derive(Debug, Clone)]
pub struct JobRecord {
    pub job_id: Uuid,
    pub run_id: Uuid,
    pub service_code: String,
    pub tenant_id: String,
    pub api_key_id: String,
    pub user_id: Option<String>,
    pub resume_secret_hash: Option<String>,
    pub lease_token: i64,
    pub lease_owner: Option<String>,
    pub lease_run_id: Option<Uuid>,
    pub progress_json: Option<serde_json::Value>,
    pub stale_after: Option<DateTime<Utc>>,
    pub idempotency_key: String,
    pub idempotency_payload_hash: String,
    pub request_payload_hash: String,
    pub status: JobStatus,
    pub request_json: serde_json::Value,
    pub result_json: Option<serde_json::Value>,
    pub error_json: Option<serde_json::Value>,
    pub generation_run_id: Option<Uuid>,
    pub attempt_count: i32,
    pub max_attempts: i32,
    pub submitted_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
pub struct NewJobRecord {
    pub run_id: Uuid,
    pub service_code: String,
    pub tenant_id: String,
    pub api_key_id: String,
    pub user_id: Option<String>,
    pub resume_secret_hash: Option<String>,
    pub idempotency_key: String,
    pub idempotency_payload_hash: String,
    pub request_payload_hash: String,
    pub request_json: serde_json::Value,
    pub expires_at: Option<DateTime<Utc>>,
    pub max_attempts: i32,
}

#[derive(Debug, Clone)]
pub enum IdempotentJobClaim {
    Inserted {
        run_id: Uuid,
    },
    Replay(JobRecord),
    InProgress {
        run_id: Uuid,
        status: JobStatus,
        progress: Option<serde_json::Value>,
    },
    Conflict {
        existing_service_code: String,
    },
    ApiKeyMismatch {
        run_id: Uuid,
    },
    PayloadMismatch {
        run_id: Uuid,
    },
}

mod lease;
mod submission;

pub struct JobPersistence {
    pool: PgPool,
}

impl JobPersistence {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub async fn purge_expired_terminal_jobs(&self) -> Result<u64, sqlx::Error> {
        let count = sqlx::query_scalar::<_, i64>(
            r#"
            WITH deleted AS (
                DELETE FROM llm_jobs
                WHERE expires_at IS NOT NULL AND expires_at < NOW()
                  AND status IN ('completed', 'failed', 'safety_rejected', 'cancelled', 'expired')
                RETURNING run_id, generation_run_id, job_contract_version, service_code
            ), protected AS (
                SELECT d.run_id, d.generation_run_id FROM deleted d
                WHERE d.job_contract_version IS NOT NULL OR NOT EXISTS (
                    SELECT 1 FROM llm_integration_services s
                    WHERE s.service_code = d.service_code
                      AND s.orchestration_mode = 'interpretation_only'
                      AND s.service_request_contract = 'integration_job_request_v1'
                      AND right(s.service_code, 13) = '_from_payload'
                )
            ), reserved AS (
                INSERT INTO llm_protected_run_ids (run_id)
                SELECT run_id FROM protected
                UNION
                SELECT generation_run_id FROM protected WHERE generation_run_id IS NOT NULL
                ON CONFLICT DO NOTHING
            )
            SELECT count(*) FROM deleted
            "#,
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(count as u64)
    }
}

#[derive(Debug, sqlx::FromRow)]
struct JobRow {
    job_id: Uuid,
    run_id: Uuid,
    service_code: String,
    tenant_id: String,
    api_key_id: String,
    user_id: Option<String>,
    resume_secret_hash: Option<String>,
    lease_token: i64,
    lease_owner: Option<String>,
    lease_run_id: Option<Uuid>,
    progress_json: Option<serde_json::Value>,
    stale_after: Option<DateTime<Utc>>,
    idempotency_key: String,
    idempotency_payload_hash: String,
    request_payload_hash: String,
    status: String,
    request_json: serde_json::Value,
    result_json: Option<serde_json::Value>,
    error_json: Option<serde_json::Value>,
    generation_run_id: Option<Uuid>,
    attempt_count: i32,
    max_attempts: i32,
    submitted_at: DateTime<Utc>,
    started_at: Option<DateTime<Utc>>,
    completed_at: Option<DateTime<Utc>>,
    expires_at: Option<DateTime<Utc>>,
}

impl JobRow {
    fn into_record(self) -> Option<JobRecord> {
        let status = JobStatus::parse(&self.status)?;
        Some(JobRecord {
            job_id: self.job_id,
            run_id: self.run_id,
            service_code: self.service_code,
            tenant_id: self.tenant_id,
            api_key_id: self.api_key_id,
            user_id: self.user_id,
            resume_secret_hash: self.resume_secret_hash,
            lease_token: self.lease_token,
            lease_owner: self.lease_owner,
            lease_run_id: self.lease_run_id,
            progress_json: self.progress_json,
            stale_after: self.stale_after,
            idempotency_key: self.idempotency_key,
            idempotency_payload_hash: self.idempotency_payload_hash,
            request_payload_hash: self.request_payload_hash,
            status,
            request_json: self.request_json,
            result_json: self.result_json,
            error_json: self.error_json,
            generation_run_id: self.generation_run_id,
            attempt_count: self.attempt_count,
            max_attempts: self.max_attempts,
            submitted_at: self.submitted_at,
            started_at: self.started_at,
            completed_at: self.completed_at,
            expires_at: self.expires_at,
        })
    }
}
