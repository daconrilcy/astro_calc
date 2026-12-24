use super::{JobPersistence, JobRecord, JobRow};
use crate::transaction::TransactionConnection;
use serde_json::Value;
use sqlx::{Postgres, QueryBuilder, Transaction};
use uuid::Uuid;

enum LeaseChange<'a> {
    Heartbeat(i64),
    Progress(&'a Value),
    Completed(&'a Value, Option<Uuid>),
    Failed(&'a Value, bool),
    SafetyRejected(&'a Value),
}

impl JobPersistence {
    pub async fn claim_next_queued_job(
        &self,
        worker_id: &str,
        stale_secs: i64,
    ) -> Result<Option<JobRecord>, sqlx::Error> {
        if worker_id.trim().is_empty() {
            return Err(sqlx::Error::Protocol("empty worker identity".into()));
        }
        let mut connection = TransactionConnection::acquire(&self.pool).await?;
        let mut tx = connection.begin().await?;
        let job_id = sqlx::query_scalar::<_, Uuid>(
            r#"
            SELECT job_id FROM llm_jobs
            WHERE (status = 'queued' AND (retry_after IS NULL OR retry_after <= clock_timestamp()))
               OR (status = 'running' AND stale_after <= clock_timestamp())
            ORDER BY submitted_at, job_id
            FOR UPDATE SKIP LOCKED LIMIT 1
            "#,
        )
        .fetch_optional(&mut *tx)
        .await?;
        let Some(job_id) = job_id else {
            tx.commit().await?;
            connection.confirm_finished();
            return Ok(None);
        };
        let lease_run_id = Uuid::new_v4();
        reserve_lease_run(&mut tx, job_id, lease_run_id).await?;
        let changed = sqlx::query(
            r#"
            UPDATE llm_jobs SET status = 'running',
                lease_token = lease_token + 1, lease_owner = $2, lease_run_id = $3,
                started_at = COALESCE(started_at, clock_timestamp()),
                heartbeat_at = clock_timestamp(),
                stale_after = clock_timestamp() + $4 * INTERVAL '1 second',
                retry_after = NULL
            WHERE job_id = $1 AND (
                (status = 'queued' AND (retry_after IS NULL OR retry_after <= clock_timestamp()))
                OR (status = 'running' AND stale_after <= clock_timestamp())
            )
            "#,
        )
        .bind(job_id)
        .bind(worker_id)
        .bind(lease_run_id)
        .bind(stale_secs.max(1))
        .execute(&mut *tx)
        .await?
        .rows_affected();
        let record = if changed == 1 {
            load_claim(&mut tx, job_id).await?
        } else {
            None
        };
        tx.commit().await?;
        connection.confirm_finished();
        Ok(record)
    }

    pub async fn recover_stale_running_jobs(&self) -> Result<u64, sqlx::Error> {
        let result = sqlx::query(
            r#"
            WITH locked AS MATERIALIZED (
                SELECT job_id FROM llm_jobs
                WHERE status = 'running' AND stale_after <= clock_timestamp()
                FOR UPDATE SKIP LOCKED
            )
            UPDATE llm_jobs j SET status = 'queued', lease_owner = NULL, lease_run_id = NULL,
                stale_after = NULL, retry_after = NULL
            FROM locked WHERE j.job_id = locked.job_id AND j.status = 'running'
              AND j.stale_after <= clock_timestamp()
            "#,
        )
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected())
    }

    pub async fn touch_heartbeat(
        &self,
        job: &JobRecord,
        stale_secs: i64,
    ) -> Result<bool, sqlx::Error> {
        self.change_lease(job, LeaseChange::Heartbeat(stale_secs))
            .await
    }

    pub async fn mark_progress(
        &self,
        job: &JobRecord,
        progress: &Value,
    ) -> Result<bool, sqlx::Error> {
        self.change_lease(job, LeaseChange::Progress(progress))
            .await
    }

    pub async fn mark_completed(
        &self,
        job: &JobRecord,
        result: &Value,
        generation_run_id: Option<Uuid>,
    ) -> Result<bool, sqlx::Error> {
        self.change_lease(job, LeaseChange::Completed(result, generation_run_id))
            .await
    }

    pub async fn mark_failed(
        &self,
        job: &JobRecord,
        error: &Value,
        retry: bool,
    ) -> Result<bool, sqlx::Error> {
        self.change_lease(job, LeaseChange::Failed(error, retry))
            .await
    }

    pub async fn mark_safety_rejected(
        &self,
        job: &JobRecord,
        error: &Value,
    ) -> Result<bool, sqlx::Error> {
        self.change_lease(job, LeaseChange::SafetyRejected(error))
            .await
    }

    async fn change_lease(
        &self,
        job: &JobRecord,
        change: LeaseChange<'_>,
    ) -> Result<bool, sqlx::Error> {
        let mut connection = TransactionConnection::acquire(&self.pool).await?;
        let mut tx = connection.begin().await?;
        // Lock by identity first. The clock check belongs to the subsequent UPDATE.
        let locked = sqlx::query_scalar::<_, Uuid>(
            "SELECT job_id FROM llm_jobs WHERE job_id = $1 FOR UPDATE",
        )
        .bind(job.job_id)
        .fetch_optional(&mut *tx)
        .await?;
        if locked.is_none() {
            tx.commit().await?;
            connection.confirm_finished();
            return Ok(false);
        }
        let mut query = QueryBuilder::<Postgres>::new("UPDATE llm_jobs SET ");
        match change {
            LeaseChange::Heartbeat(secs) => {
                query
                    .push("heartbeat_at = clock_timestamp(), stale_after = clock_timestamp() + ")
                    .push_bind(secs.max(1))
                    .push(" * INTERVAL '1 second'");
            }
            LeaseChange::Progress(progress) => {
                query.push("status = 'queued', progress_json = ").push_bind(progress)
                    .push(", lease_owner = NULL, lease_run_id = NULL, stale_after = NULL, retry_after = NULL");
            }
            LeaseChange::Completed(result, generation) => {
                query.push("status = 'completed', result_json = ").push_bind(result)
                    .push(", error_json = NULL, completed_at = clock_timestamp(), generation_run_id = ")
                    .push("(SELECT id FROM llm_generation_runs WHERE id = ").push_bind(generation)
                    .push("::uuid), lease_owner = NULL, lease_run_id = NULL, stale_after = NULL, progress_json = NULL");
            }
            LeaseChange::Failed(error, retry) => {
                let retry_condition = if retry {
                    "attempt_count + 1 < max_attempts"
                } else {
                    "false"
                };
                query.push("status = CASE WHEN ").push(retry_condition)
                    .push(" THEN 'queued' ELSE 'failed' END, attempt_count = attempt_count + 1, last_error_json = ")
                    .push_bind(error).push(", error_json = CASE WHEN ").push(retry_condition)
                    .push(" THEN NULL ELSE ").push_bind(error)
                    .push("::jsonb END, completed_at = CASE WHEN ").push(retry_condition)
                    .push(" THEN NULL ELSE clock_timestamp() END, retry_after = CASE WHEN ")
                    .push(retry_condition).push(" THEN clock_timestamp() + INTERVAL '10 seconds' ELSE NULL END")
                    .push(", lease_owner = NULL, lease_run_id = NULL, stale_after = NULL, progress_json = CASE WHEN ")
                    .push(retry_condition).push(" THEN progress_json ELSE NULL END");
            }
            LeaseChange::SafetyRejected(error) => {
                query.push("status = 'safety_rejected', error_json = ").push_bind(error)
                    .push(", last_error_json = ").push_bind(error)
                    .push(", completed_at = clock_timestamp(), lease_owner = NULL, lease_run_id = NULL, stale_after = NULL, progress_json = NULL");
            }
        }
        query
            .push(" WHERE job_id = ")
            .push_bind(job.job_id)
            .push(" AND status = 'running' AND lease_token = ")
            .push_bind(job.lease_token)
            .push(" AND lease_owner = ")
            .push_bind(job.lease_owner.as_deref())
            .push(" AND lease_run_id = ")
            .push_bind(job.lease_run_id)
            .push(" AND stale_after > clock_timestamp()");
        let legacy_payload = "job_contract_version IS NULL AND EXISTS (SELECT 1 FROM llm_integration_services s WHERE s.service_code = llm_jobs.service_code AND s.orchestration_mode = 'interpretation_only' AND s.service_request_contract = 'integration_job_request_v1' AND right(s.service_code, 13) = '_from_payload')";
        query.push(" AND (EXISTS (SELECT 1 FROM llm_protected_run_ids p WHERE p.run_id = llm_jobs.lease_run_id) OR (")
            .push(legacy_payload).push("))");
        if let LeaseChange::Progress(progress) = change {
            query
                .push(" AND (progress_json IS NULL OR ((progress_json->>'total')::numeric = (")
                .push_bind(progress)
                .push("::jsonb->>'total')::numeric AND (progress_json->>'cursor')::numeric < (")
                .push_bind(progress)
                .push("::jsonb->>'cursor')::numeric))");
        }
        if let LeaseChange::Completed(_, Some(generation)) = change {
            query
                .push(" AND (lease_run_id = ")
                .push_bind(generation)
                .push(" OR (")
                .push(legacy_payload)
                .push("))");
        }
        let changed = query.build().execute(&mut *tx).await?.rows_affected();
        tx.commit().await?;
        connection.confirm_finished();
        Ok(changed == 1)
    }
}

async fn reserve_lease_run(
    tx: &mut Transaction<'_, Postgres>,
    job_id: Uuid,
    run_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO llm_protected_run_ids (run_id)
        SELECT $2 FROM llm_jobs j WHERE j.job_id = $1
          AND (j.job_contract_version IS NOT NULL OR NOT EXISTS (
            SELECT 1 FROM llm_integration_services s WHERE s.service_code = j.service_code
              AND s.orchestration_mode = 'interpretation_only'
              AND s.service_request_contract = 'integration_job_request_v1'
              AND right(s.service_code, 13) = '_from_payload'
          ))
        "#,
    )
    .bind(job_id)
    .bind(run_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn load_claim(
    tx: &mut Transaction<'_, Postgres>,
    job_id: Uuid,
) -> Result<Option<JobRecord>, sqlx::Error> {
    let row = sqlx::query_as::<_, JobRow>(
        r#"
        SELECT job_id, run_id, service_code, tenant_id, api_key_id, user_id,
               idempotency_key, idempotency_payload_hash, request_payload_hash, resume_secret_hash,
               lease_token, lease_owner, lease_run_id, progress_json, stale_after,
               status, request_json, result_json, error_json, generation_run_id,
               attempt_count, max_attempts, submitted_at, started_at, completed_at, expires_at
        FROM llm_jobs WHERE job_id = $1
        "#,
    )
    .bind(job_id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(row.and_then(JobRow::into_record))
}
