-- Historical terminal jobs retain their existing fields and have no lease.
ALTER TABLE public.llm_jobs
    ADD COLUMN IF NOT EXISTS lease_token BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS lease_owner TEXT,
    ADD COLUMN IF NOT EXISTS lease_run_id UUID,
    ADD COLUMN IF NOT EXISTS progress_json JSONB;

ALTER TABLE public.llm_jobs DROP CONSTRAINT IF EXISTS chk_llm_jobs_lease_token;
ALTER TABLE public.llm_jobs DROP CONSTRAINT IF EXISTS chk_llm_jobs_lease;
ALTER TABLE public.llm_jobs DROP CONSTRAINT IF EXISTS chk_llm_jobs_progress;
ALTER TABLE public.llm_jobs ADD CONSTRAINT chk_llm_jobs_lease_token CHECK (lease_token >= 0);
ALTER TABLE public.llm_jobs ADD CONSTRAINT chk_llm_jobs_lease CHECK (
    (status = 'running' AND lease_token > 0 AND lease_owner IS NOT NULL
        AND btrim(lease_owner) <> '' AND lease_run_id IS NOT NULL AND stale_after IS NOT NULL)
    OR (status <> 'running' AND lease_owner IS NULL AND lease_run_id IS NULL)
);
ALTER TABLE public.llm_jobs ADD CONSTRAINT chk_llm_jobs_progress CHECK (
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
);
