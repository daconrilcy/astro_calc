-- Jobs async integration API (file d'attente worker)

CREATE TABLE IF NOT EXISTS llm_jobs (
    job_id                    UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    run_id                    UUID UNIQUE NOT NULL,

    service_code              TEXT NOT NULL REFERENCES llm_integration_services(service_code),

    tenant_id                 TEXT NOT NULL DEFAULT 'default',
    api_key_id                TEXT NOT NULL,
    user_id                   TEXT NULL,
    resume_secret_hash        TEXT NULL,
    job_contract_version      TEXT NULL,
    lease_token               BIGINT NOT NULL DEFAULT 0,
    lease_owner               TEXT NULL,
    lease_run_id              UUID NULL,
    progress_json             JSONB NULL,

    idempotency_key           TEXT NOT NULL,
    idempotency_payload_hash  TEXT NOT NULL,
    request_payload_hash      TEXT NOT NULL,

    status                    TEXT NOT NULL CHECK (status IN (
        'queued',
        'running',
        'completed',
        'failed',
        'safety_rejected',
        'cancelled',
        'expired'
    )),

    request_json              JSONB NOT NULL,
    result_json               JSONB NULL,
    error_json                JSONB NULL,
    last_error_json           JSONB NULL,

    generation_run_id         UUID NULL REFERENCES llm_generation_runs(id),

    attempt_count             INT NOT NULL DEFAULT 0,
    max_attempts              INT NOT NULL DEFAULT 3,
    retry_after               TIMESTAMPTZ NULL,

    submitted_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    started_at                TIMESTAMPTZ NULL,
    heartbeat_at              TIMESTAMPTZ NULL,
    completed_at              TIMESTAMPTZ NULL,
    stale_after               TIMESTAMPTZ NULL,
    expires_at                TIMESTAMPTZ NULL,

    CONSTRAINT chk_llm_jobs_scope CHECK (
        (job_contract_version IS NULL AND resume_secret_hash IS NULL)
        OR (job_contract_version IS NOT NULL
            AND job_contract_version = 'integration_job_request_v2'
            AND resume_secret_hash IS NOT NULL
            AND resume_secret_hash ~ '^[0-9a-f]{64}$')
    ),
    CONSTRAINT chk_llm_jobs_lease_token CHECK (lease_token >= 0),
    CONSTRAINT chk_llm_jobs_lease CHECK (
        (status = 'running' AND lease_token > 0 AND lease_owner IS NOT NULL
            AND btrim(lease_owner) <> '' AND lease_run_id IS NOT NULL AND stale_after IS NOT NULL)
        OR (status <> 'running' AND lease_owner IS NULL AND lease_run_id IS NULL)
    ),
    CONSTRAINT chk_llm_jobs_progress CHECK (
        progress_json IS NULL OR
        CASE WHEN status IN ('queued', 'running') AND jsonb_typeof(progress_json) = 'object'
            AND progress_json - 'cursor' - 'total' = '{}'::jsonb
            AND jsonb_typeof(progress_json->'cursor') = 'number'
            AND jsonb_typeof(progress_json->'total') = 'number'
            AND progress_json->>'cursor' ~ '^[0-9]+$'
            AND progress_json->>'total' ~ '^[0-9]+$'
        THEN (progress_json->>'cursor')::numeric > 0
            AND (progress_json->>'cursor')::numeric < (progress_json->>'total')::numeric
        ELSE false END
    )
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_llm_jobs_legacy_scope
    ON llm_jobs (tenant_id, idempotency_key) WHERE job_contract_version IS NULL;

CREATE UNIQUE INDEX IF NOT EXISTS uq_llm_jobs_protected_scope
    ON llm_jobs (tenant_id, api_key_id, resume_secret_hash, idempotency_key)
    WHERE job_contract_version IS NOT NULL;

CREATE TABLE IF NOT EXISTS llm_protected_run_ids (
    run_id UUID PRIMARY KEY
);

CREATE INDEX IF NOT EXISTS idx_llm_jobs_worker_queue
    ON llm_jobs (status, retry_after, submitted_at)
    WHERE status = 'queued';

CREATE INDEX IF NOT EXISTS idx_llm_jobs_running_stale
    ON llm_jobs (status, stale_after)
    WHERE status = 'running';

CREATE INDEX IF NOT EXISTS idx_llm_jobs_tenant_run
    ON llm_jobs (tenant_id, run_id);
