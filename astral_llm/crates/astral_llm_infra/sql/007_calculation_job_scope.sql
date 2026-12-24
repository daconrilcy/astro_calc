-- The migration executor installs llm_generation_runs.sql before this delta.
CREATE TABLE IF NOT EXISTS public.llm_jobs (
    job_id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    run_id UUID UNIQUE NOT NULL,
    service_code TEXT NOT NULL REFERENCES public.llm_integration_services(service_code),
    tenant_id TEXT NOT NULL DEFAULT 'default',
    api_key_id TEXT NOT NULL,
    user_id TEXT,
    idempotency_key TEXT NOT NULL,
    idempotency_payload_hash TEXT NOT NULL,
    request_payload_hash TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN (
        'queued', 'running', 'completed', 'failed', 'safety_rejected', 'cancelled', 'expired'
    )),
    request_json JSONB NOT NULL,
    result_json JSONB,
    error_json JSONB,
    last_error_json JSONB,
    generation_run_id UUID REFERENCES public.llm_generation_runs(id),
    attempt_count INT NOT NULL DEFAULT 0,
    max_attempts INT NOT NULL DEFAULT 3,
    retry_after TIMESTAMPTZ,
    submitted_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    started_at TIMESTAMPTZ,
    heartbeat_at TIMESTAMPTZ,
    completed_at TIMESTAMPTZ,
    stale_after TIMESTAMPTZ,
    expires_at TIMESTAMPTZ
);

ALTER TABLE public.llm_jobs
    ADD COLUMN IF NOT EXISTS resume_secret_hash TEXT,
    ADD COLUMN IF NOT EXISTS job_contract_version TEXT;
ALTER TABLE public.llm_jobs DROP CONSTRAINT IF EXISTS llm_jobs_tenant_id_idempotency_key_key;
ALTER TABLE public.llm_jobs DROP CONSTRAINT IF EXISTS chk_llm_jobs_scope;
ALTER TABLE public.llm_jobs ADD CONSTRAINT chk_llm_jobs_scope CHECK (
    (job_contract_version IS NULL AND resume_secret_hash IS NULL)
    OR (job_contract_version IS NOT NULL
        AND job_contract_version = 'integration_job_request_v2'
        AND resume_secret_hash IS NOT NULL
        AND resume_secret_hash ~ '^[0-9a-f]{64}$')
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_llm_jobs_legacy_scope
    ON public.llm_jobs (tenant_id, idempotency_key) WHERE job_contract_version IS NULL;
CREATE UNIQUE INDEX IF NOT EXISTS uq_llm_jobs_protected_scope
    ON public.llm_jobs (tenant_id, api_key_id, resume_secret_hash, idempotency_key)
    WHERE job_contract_version IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_llm_jobs_worker_queue
    ON public.llm_jobs (status, retry_after, submitted_at) WHERE status = 'queued';
CREATE INDEX IF NOT EXISTS idx_llm_jobs_running_stale
    ON public.llm_jobs (status, stale_after) WHERE status = 'running';
CREATE INDEX IF NOT EXISTS idx_llm_jobs_tenant_run ON public.llm_jobs (tenant_id, run_id);

-- Audit reservations survive job and generation purges.
CREATE TABLE IF NOT EXISTS public.llm_protected_run_ids (
    run_id UUID PRIMARY KEY
);
