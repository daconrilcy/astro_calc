use super::{IdempotentJobClaim, JobPersistence, JobRecord, JobRow, NewJobRecord};
use crate::transaction::TransactionConnection;
use uuid::Uuid;

impl JobPersistence {
    pub async fn claim_idempotent_insert(
        &self,
        job: &NewJobRecord,
    ) -> Result<IdempotentJobClaim, sqlx::Error> {
        let mut connection = TransactionConnection::acquire(&self.pool).await?;
        let mut tx = connection.begin().await?;
        if !is_valid_submission(&mut tx, job).await? {
            return Err(sqlx::Error::Protocol("invalid job service contract".into()));
        }
        // A purge may remove the conflicting row before it can be locked.
        for _ in 0..2 {
            if let Some(run_id) = insert_job(&mut tx, job).await? {
                if job.resume_secret_hash.is_some() {
                    sqlx::query("INSERT INTO llm_protected_run_ids (run_id) VALUES ($1)")
                        .bind(run_id)
                        .execute(&mut *tx)
                        .await?;
                }
                tx.commit().await?;
                connection.confirm_finished();
                return Ok(IdempotentJobClaim::Inserted { run_id });
            }
            if let Some(row) = locked_claim(&mut tx, job).await? {
                let record = row.into_record().ok_or(sqlx::Error::RowNotFound)?;
                let claim = classify_claim(record, job);
                tx.commit().await?;
                connection.confirm_finished();
                return Ok(claim);
            }
        }
        tx.commit().await?;
        connection.confirm_finished();
        Ok(IdempotentJobClaim::Conflict {
            existing_service_code: job.service_code.clone(),
        })
    }

    pub async fn get_job_by_run_id(
        &self,
        tenant_id: &str,
        api_key_id: &str,
        resume_secret_hash: Option<&str>,
        run_id: Uuid,
    ) -> Result<Option<JobRecord>, sqlx::Error> {
        let row = sqlx::query_as::<_, JobRow>(
            r#"
            SELECT job_id, run_id, service_code, tenant_id, api_key_id, user_id,
                   idempotency_key, idempotency_payload_hash, request_payload_hash, resume_secret_hash,
                   lease_token, lease_owner, lease_run_id, progress_json, stale_after,
                   status, request_json, result_json, error_json, generation_run_id,
                   attempt_count, max_attempts, submitted_at, started_at, completed_at, expires_at
            FROM llm_jobs j
            WHERE tenant_id = $1 AND api_key_id = $2 AND run_id = $4
              AND (($3::text IS NULL AND job_contract_version IS NULL
                    AND EXISTS (
                        SELECT 1 FROM llm_integration_services s
                        WHERE s.service_code = j.service_code
                          AND s.orchestration_mode = 'interpretation_only'
                          AND s.service_request_contract = 'integration_job_request_v1'
                          AND right(s.service_code, 13) = '_from_payload'
                    ))
                OR (job_contract_version = 'integration_job_request_v2' AND resume_secret_hash = $3))
            "#,
        )
        .bind(tenant_id)
        .bind(api_key_id)
        .bind(resume_secret_hash)
        .bind(run_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.and_then(JobRow::into_record))
    }
}

async fn is_valid_submission(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    job: &NewJobRecord,
) -> Result<bool, sqlx::Error> {
    let contract = if job.resume_secret_hash.is_some() {
        "integration_job_request_v2"
    } else {
        "integration_job_request_v1"
    };
    let found = sqlx::query_scalar::<_, String>(
        r#"
        SELECT service_code FROM llm_integration_services
        WHERE service_code = $1 AND service_request_contract = $2
          AND ($3::boolean OR (orchestration_mode = 'interpretation_only'
                              AND right(service_code, 13) = '_from_payload'))
        FOR SHARE
        "#,
    )
    .bind(&job.service_code)
    .bind(contract)
    .bind(job.resume_secret_hash.is_some())
    .fetch_optional(&mut **tx)
    .await?;
    Ok(found.is_some())
}

async fn insert_job(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    job: &NewJobRecord,
) -> Result<Option<Uuid>, sqlx::Error> {
    let version = job
        .resume_secret_hash
        .as_ref()
        .map(|_| "integration_job_request_v2");
    sqlx::query_scalar::<_, Uuid>(
            r#"
            INSERT INTO llm_jobs (
                run_id, service_code, tenant_id, api_key_id, user_id,
                idempotency_key, idempotency_payload_hash, request_payload_hash,
                status, request_json, expires_at, max_attempts, resume_secret_hash, job_contract_version
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,'queued',$9,$10,$11,$12,$13)
            ON CONFLICT DO NOTHING RETURNING run_id
            "#,
        )
        .bind(job.run_id)
        .bind(&job.service_code)
        .bind(&job.tenant_id)
        .bind(&job.api_key_id)
        .bind(&job.user_id)
        .bind(&job.idempotency_key)
        .bind(&job.idempotency_payload_hash)
        .bind(&job.request_payload_hash)
        .bind(&job.request_json)
        .bind(job.expires_at)
        .bind(job.max_attempts)
        .bind(&job.resume_secret_hash)
        .bind(version)
        .fetch_optional(&mut **tx)
        .await
}

async fn locked_claim(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    job: &NewJobRecord,
) -> Result<Option<JobRow>, sqlx::Error> {
    sqlx::query_as::<_, JobRow>(
            r#"
            SELECT job_id, run_id, service_code, tenant_id, api_key_id, user_id,
                   idempotency_key, idempotency_payload_hash, request_payload_hash, resume_secret_hash,
                   lease_token, lease_owner, lease_run_id, progress_json, stale_after,
                   status, request_json, result_json, error_json, generation_run_id,
                   attempt_count, max_attempts, submitted_at, started_at, completed_at, expires_at
            FROM llm_jobs j
            WHERE tenant_id = $1 AND idempotency_key = $2 AND api_key_id = $3
              AND (($4::text IS NULL AND job_contract_version IS NULL
                    AND EXISTS (
                        SELECT 1 FROM llm_integration_services s
                        WHERE s.service_code = j.service_code
                          AND s.orchestration_mode = 'interpretation_only'
                          AND s.service_request_contract = 'integration_job_request_v1'
                          AND right(s.service_code, 13) = '_from_payload'
                    ))
                OR (job_contract_version = 'integration_job_request_v2'
                    AND resume_secret_hash = $4))
            FOR UPDATE OF j
            "#,
        )
        .bind(&job.tenant_id)
        .bind(&job.idempotency_key)
        .bind(&job.api_key_id)
        .bind(&job.resume_secret_hash)
        .fetch_optional(&mut **tx)
        .await
}

fn classify_claim(record: JobRecord, job: &NewJobRecord) -> IdempotentJobClaim {
    if record.api_key_id != job.api_key_id {
        return IdempotentJobClaim::ApiKeyMismatch {
            run_id: record.run_id,
        };
    }
    if record.service_code != job.service_code {
        return IdempotentJobClaim::Conflict {
            existing_service_code: record.service_code,
        };
    }
    if record.idempotency_payload_hash != job.idempotency_payload_hash {
        return IdempotentJobClaim::PayloadMismatch {
            run_id: record.run_id,
        };
    }
    if record.status.is_terminal() {
        IdempotentJobClaim::Replay(record)
    } else {
        IdempotentJobClaim::InProgress {
            run_id: record.run_id,
            status: record.status,
            progress: record.progress_json,
        }
    }
}
