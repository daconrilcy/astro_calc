use std::sync::Arc;
use std::time::Duration;

use astral_llm_application::{
    job_error_from_reading, unified_result_envelope, GenerateReadingUseCase,
    IntegrationJobExecutor, IntegrationJobValidator, UnifiedReadingOutcome, UnifiedReadingResult,
};
use astral_llm_domain::{
    integration::IntegrationService, GenerateReadingResponse, GenerationError, GenerationErrorCode,
};
use astral_llm_infra::{
    canonical_json_hash::canonical_json_hash, CalculatorClient, JobPersistence, JobRecord,
    MercurePublisher,
};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::calculator_port::WorkerCalculatorPort;

/// A single-claim worker. The caller controls polling and shutdown.
pub struct Worker {
    jobs: Arc<JobPersistence>,
    use_case: Arc<GenerateReadingUseCase>,
    calculator: CalculatorClient,
    publisher: MercurePublisher,
    worker_id: String,
    stale_secs: i64,
}

impl Worker {
    pub fn new(
        jobs: Arc<JobPersistence>,
        use_case: Arc<GenerateReadingUseCase>,
        calculator: CalculatorClient,
        publisher: MercurePublisher,
        worker_id: String,
        stale_secs: i64,
    ) -> Self {
        Self {
            jobs,
            use_case,
            calculator,
            publisher,
            worker_id,
            stale_secs: stale_secs.max(1),
        }
    }

    /// Process at most one claim. An empty queue returns immediately.
    pub async fn tick(&self) -> Result<bool, sqlx::Error> {
        self.jobs.purge_expired_terminal_jobs().await?;
        self.jobs.recover_stale_running_jobs().await?;
        let Some(job) = self
            .jobs
            .claim_next_queued_job(&self.worker_id, self.stale_secs)
            .await?
        else {
            return Ok(false);
        };
        self.process_claim(&job).await?;
        Ok(true)
    }

    async fn process_claim(&self, job: &JobRecord) -> Result<(), sqlx::Error> {
        let Some(service) = self
            .use_case
            .catalog()
            .integration_service(&job.service_code)
            .cloned()
        else {
            return self.fail(job, None, "SERVICE_NOT_FOUND", false).await;
        };
        let validated =
            match IntegrationJobValidator::new().validate_job(&job.request_json, &service) {
                Ok(validated) => validated,
                Err(error) => {
                    return self
                        .fail(job, Some(&service), error.detail().code.as_str(), false)
                        .await
                }
            };
        let Some(run_id) = job.lease_run_id else {
            return self.fail(job, Some(&service), "INVALID_LEASE", false).await;
        };
        let calculator = WorkerCalculatorPort::new(
            job_client(&self.calculator, job),
            self.jobs.clone(),
            job.clone(),
            self.stale_secs,
        );
        let executor = IntegrationJobExecutor::new(&calculator, &self.use_case);
        let id = run_id.to_string();
        let execution = executor.execute(&service, &validated, Some(&id));
        let Some(outcome) = self.with_heartbeat(job, execution).await? else {
            return Ok(());
        };
        match outcome {
            Ok(result) => self.handle_result(job, &service, result).await,
            Err(error) => self.handle_error(job, &service, &error).await,
        }
    }

    async fn with_heartbeat<F: std::future::Future>(
        &self,
        job: &JobRecord,
        execution: F,
    ) -> Result<Option<F::Output>, sqlx::Error> {
        if !self.jobs.touch_heartbeat(job, self.stale_secs).await? {
            return Ok(None);
        }
        let period = Duration::from_millis((self.stale_secs as u64 * 1000 / 3).max(1));
        let mut heartbeat = tokio::time::interval_at(tokio::time::Instant::now() + period, period);
        tokio::pin!(execution);
        loop {
            tokio::select! {
                biased;
                _ = heartbeat.tick() => {
                    if !self.jobs.touch_heartbeat(job, self.stale_secs).await? {
                        return Ok(None);
                    }
                }
                result = &mut execution => return Ok(Some(result)),
            }
        }
    }

    async fn handle_result(
        &self,
        job: &JobRecord,
        service: &IntegrationService,
        result: UnifiedReadingResult,
    ) -> Result<(), sqlx::Error> {
        match result.outcome {
            UnifiedReadingOutcome::Progress(progress) => {
                if valid_progress(&progress) {
                    self.jobs.mark_progress(job, &progress).await?;
                    Ok(())
                } else {
                    self.fail(job, Some(service), "INVALID_PROGRESS", false)
                        .await
                }
            }
            UnifiedReadingOutcome::Json(envelope) => {
                let generation = if envelope["reading_status"] == "available" {
                    reserved_generation(job, &result.run_id)
                } else {
                    None
                };
                if envelope["reading_status"] == "available" && generation.is_none() {
                    return self
                        .fail(job, Some(service), "INVALID_GENERATION_ID", false)
                        .await;
                }
                self.complete(job, service, &envelope, generation).await
            }
            UnifiedReadingOutcome::Reading {
                calculation,
                reading,
                reading_completeness,
                explanations,
            } => {
                let envelope = unified_result_envelope(
                    calculation,
                    &reading,
                    reading_completeness,
                    explanations,
                    job.resume_secret_hash.is_some(),
                );
                self.handle_reading(job, service, &result.run_id, &reading, &envelope)
                    .await
            }
        }
    }

    async fn handle_reading(
        &self,
        job: &JobRecord,
        service: &IntegrationService,
        run_id: &str,
        reading: &GenerateReadingResponse,
        envelope: &Value,
    ) -> Result<(), sqlx::Error> {
        match reading {
            GenerateReadingResponse::Success { .. } => {
                let generation =
                    reserved_generation(job, run_id).filter(|_| reading.run_id() == run_id);
                if generation.is_none() {
                    return self
                        .fail(job, Some(service), "INVALID_GENERATION_ID", false)
                        .await;
                }
                self.complete(job, service, envelope, generation).await
            }
            GenerateReadingResponse::SafetyRejected { .. } => {
                let error = job_error_from_reading(reading);
                let safe =
                    json!({"code": error["code"], "message": "Reading rejected by safety policy"});
                let changed = self.jobs.mark_safety_rejected(job, &safe).await?;
                self.publish(changed, job, service, "safety_rejected").await;
                Ok(())
            }
            GenerateReadingResponse::Failed { error, .. } => {
                self.fail(
                    job,
                    Some(service),
                    error.code.as_str(),
                    retryable(error.code),
                )
                .await
            }
        }
    }

    async fn complete(
        &self,
        job: &JobRecord,
        service: &IntegrationService,
        result: &Value,
        generation: Option<Uuid>,
    ) -> Result<(), sqlx::Error> {
        let changed = self.jobs.mark_completed(job, result, generation).await?;
        self.publish(changed, job, service, "completed").await;
        Ok(())
    }

    async fn handle_error(
        &self,
        job: &JobRecord,
        service: &IntegrationService,
        error: &GenerationError,
    ) -> Result<(), sqlx::Error> {
        let code = error.detail().code;
        let rejection = (code == GenerationErrorCode::InvalidInput)
            .then_some(error.detail().details.as_ref())
            .flatten()
            .and_then(|d| {
                serde_json::from_value::<astral_llm_domain::integration::WindowRejection>(
                    d["window_rejection"].clone(),
                )
                .ok()
            });
        self.fail(
            job,
            Some(service),
            rejection.map_or(code.as_str(), |r| r.code()),
            retryable(code),
        )
        .await
    }

    async fn fail(
        &self,
        job: &JobRecord,
        service: Option<&IntegrationService>,
        code: &str,
        recoverable: bool,
    ) -> Result<(), sqlx::Error> {
        let retry = recoverable && job.attempt_count.saturating_add(1) < job.max_attempts;
        let message = match code {
            "WINDOW_EXPIRED" | "WINDOW_NOT_FOUND" | "WINDOW_VERSION_CHANGED" => {
                "Submit a new request with a new idempotency key."
            }
            _ => "Job processing failed",
        };
        let error = json!({"code": code, "message": message});
        let changed = self.jobs.mark_failed(job, &error, retry).await?;
        if !retry {
            if let Some(service) = service {
                self.publish(changed, job, service, "failed").await;
            }
        }
        Ok(())
    }

    async fn publish(
        &self,
        changed: bool,
        job: &JobRecord,
        service: &IntegrationService,
        status: &str,
    ) {
        if changed && job.resume_secret_hash.is_none() && MercurePublisher::permits_service(service)
        {
            self.publisher
                .publish_job_status(service, &job.tenant_id, &job.run_id.to_string(), status)
                .await;
        }
    }
}

fn reserved_generation(job: &JobRecord, run_id: &str) -> Option<Uuid> {
    let id = Uuid::parse_str(run_id).ok()?;
    (job.lease_run_id == Some(id)).then_some(id)
}

fn job_client(client: &CalculatorClient, job: &JobRecord) -> CalculatorClient {
    let owner = canonical_json_hash(&json!({
        "version": "calculation_owner_v1", "tenant_id": job.tenant_id,
        "api_key_id": job.api_key_id, "resume_secret_hash": job.resume_secret_hash
    }));
    let secret =
        canonical_json_hash(&json!({"version": "calculation_job_secret_v1", "job_id": job.job_id}));
    let key =
        canonical_json_hash(&json!({"version": "calculation_job_key_v1", "job_id": job.job_id}));
    client.for_job(&owner, &secret, &key, job.progress_json.is_some())
}

fn valid_progress(progress: &Value) -> bool {
    matches!((progress["cursor"].as_u64(), progress["total"].as_u64()), (Some(cursor), Some(total)) if cursor > 0 && cursor < total)
}

fn retryable(code: GenerationErrorCode) -> bool {
    matches!(
        code,
        GenerationErrorCode::ProviderTimeout
            | GenerationErrorCode::ProviderRateLimited
            | GenerationErrorCode::ProviderUnavailable
            | GenerationErrorCode::PersistenceFailed
    )
}
