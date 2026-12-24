-- The reservation is operational state and survives a generation rollback.
CREATE TABLE IF NOT EXISTS public.astral_calculation_id_reservations (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    high_water bigint NOT NULL CHECK (high_water BETWEEN 0 AND 2147483646)
);
INSERT INTO public.astral_calculation_id_reservations (singleton, high_water)
VALUES (true, 0) ON CONFLICT (singleton) DO NOTHING;

CREATE OR REPLACE FUNCTION public.astral_chart_id_reservation_guard()
RETURNS trigger LANGUAGE plpgsql AS $guard$
DECLARE reserved bigint;
BEGIN
    IF TG_OP = 'UPDATE' AND NEW.id = OLD.id THEN RETURN NEW; END IF;
    SELECT high_water INTO STRICT reserved FROM public.astral_calculation_id_reservations
        WHERE singleton FOR SHARE;
    IF NEW.id <= reserved THEN
        RAISE EXCEPTION 'Chart identifier is reserved for a retired generation';
    END IF;
    RETURN NEW;
END $guard$;
DROP TRIGGER IF EXISTS astral_chart_id_reservation_guard ON public.astral_chart_calculations;
CREATE TRIGGER astral_chart_id_reservation_guard
    BEFORE INSERT OR UPDATE OF id ON public.astral_chart_calculations
    FOR EACH ROW EXECUTE FUNCTION public.astral_chart_id_reservation_guard();

-- Read-only admission check shared by the calculator, LLM and migration verifier.
CREATE OR REPLACE FUNCTION public.astral_calculation_admission_ready(expected_catalog jsonb)
RETURNS boolean LANGUAGE plpgsql STABLE AS $admission$
BEGIN
    IF (SELECT count(*) <> 1 OR min(revision) <> '009'
        FROM public.astral_calculation_schema_revisions)
       OR NOT public.astral_projection_catalog_ready()
       OR NOT public.astral_calculation_catalog_ready() THEN RETURN false; END IF;

    IF NOT EXISTS (
        SELECT 1 FROM pg_trigger
        WHERE tgrelid = 'public.astral_chart_calculations'::regclass
          AND tgname = 'astral_chart_id_reservation_guard' AND tgenabled = 'O'
          AND tgtype = 23 AND tgfoid = 'public.astral_chart_id_reservation_guard()'::regprocedure
    ) OR (SELECT count(*) FROM public.astral_calculation_id_reservations
          WHERE singleton AND high_water BETWEEN 0 AND 2147483646) <> 1 THEN RETURN false; END IF;

    IF EXISTS (
        SELECT 1 FROM (VALUES
            ('llm_jobs', 'uuid', false, 'job_id run_id'),
            ('llm_jobs', 'text', false, 'service_code tenant_id api_key_id idempotency_key idempotency_payload_hash request_payload_hash status'),
            ('llm_jobs', 'jsonb', false, 'request_json'),
            ('llm_jobs', 'uuid', true, 'generation_run_id lease_run_id'),
            ('llm_jobs', 'text', true, 'user_id resume_secret_hash job_contract_version lease_owner'),
            ('llm_jobs', 'jsonb', true, 'result_json error_json last_error_json progress_json'),
            ('llm_jobs', 'bigint', false, 'lease_token'),
            ('llm_jobs', 'integer', false, 'attempt_count max_attempts'),
            ('llm_jobs', 'timestamptz', false, 'submitted_at'),
            ('llm_jobs', 'timestamptz', true, 'retry_after started_at heartbeat_at completed_at stale_after expires_at'),
            ('llm_protected_run_ids', 'uuid', false, 'run_id'),
            ('llm_generation_runs', 'uuid', false, 'id'),
            ('llm_generation_runs', 'text', false, 'product_code astro_contract_version output_schema_version prompt_family prompt_version provider_requested model_requested status safety_status input_hash'),
            ('llm_generation_prompt_traces', 'uuid', false, 'run_id'),
            ('llm_generation_prompt_traces', 'jsonb', false, 'messages_json'),
            ('llm_generation_prompt_traces', 'text', false, 'compiled_prompt'),
            ('llm_generation_steps', 'uuid', false, 'id run_id'),
            ('llm_generation_run_token_usages', 'uuid', false, 'run_id'),
            ('llm_generation_step_token_usages', 'uuid', false, 'step_id'),
            ('llm_idempotency_records', 'uuid', false, 'run_id'),
            ('llm_idempotency_records', 'text', false, 'idempotency_key product_code input_hash status'),
            ('llm_model_characteristics', 'integer', false, 'id model_id'),
            ('llm_natal_explanation_facts', 'bigint', false, 'id'),
            ('llm_natal_explanation_facts', 'jsonb', false, 'key_json'),
            ('llm_natal_explanation_translations', 'bigint', false, 'id fact_id'),
            ('llm_natal_explanation_translations', 'text', false, 'language_code title explanation'),
            ('astral_calculation_windows', 'bigint', false, 'id cursor revision stored_bytes'),
            ('astral_calculation_windows', 'text', false, 'scope_hash key_hash identity_hash state'),
            ('astral_calculation_windows', 'text', true, 'secret_hash'),
            ('astral_calculation_windows', 'jsonb', true, 'versions_json provenance_json aggregate_json'),
            ('astral_calculation_windows', 'timestamptz', false, 'touched_at expires_at purge_at')
        ) expected(tab, kind, nullable, names)
        CROSS JOIN LATERAL unnest(string_to_array(expected.names, ' ')) AS name
        LEFT JOIN pg_class c ON c.oid = to_regclass(format('public.%I', expected.tab))
        LEFT JOIN pg_attribute a ON a.attrelid = c.oid AND a.attname = name AND NOT a.attisdropped
        WHERE a.attnum IS NULL OR a.atttypid <> expected.kind::regtype
           OR a.attnotnull = expected.nullable
    ) THEN RETURN false; END IF;

    -- The complete window contract includes defaults, identity and every constraint.
    IF (SELECT count(*) FROM pg_attribute
        WHERE attrelid = 'public.astral_calculation_windows'::regclass
          AND attnum > 0 AND NOT attisdropped) <> 15
       OR EXISTS (
        SELECT 1 FROM pg_attribute a
        LEFT JOIN pg_attrdef d ON d.adrelid = a.attrelid AND d.adnum = a.attnum
        WHERE a.attrelid = 'public.astral_calculation_windows'::regclass
          AND a.attnum > 0 AND NOT a.attisdropped AND (
            a.attidentity::text <> CASE WHEN a.attname = 'id' THEN 'a' ELSE '' END
            OR pg_get_expr(d.adbin, d.adrelid) IS DISTINCT FROM
                CASE WHEN a.attname IN ('cursor', 'revision', 'stored_bytes') THEN '0' END
          )
    ) OR (SELECT count(*) FROM pg_constraint
          WHERE conrelid = 'public.astral_calculation_windows'::regclass AND contype <> 'n') <> 12
       OR EXISTS (
        SELECT 1 FROM (VALUES
            ('astral_calculation_windows_cursor_check', $def$CHECK ((cursor >= 0))$def$),
            ('astral_calculation_windows_revision_check', $def$CHECK ((revision >= 0))$def$),
            ('astral_calculation_windows_stored_bytes_check', $def$CHECK ((stored_bytes >= 0))$def$),
            ('astral_calculation_windows_identity_hash_check', $def$CHECK ((identity_hash ~ '^[0-9a-f]{64}$'::text))$def$),
            ('astral_calculation_windows_key_hash_check', $def$CHECK ((key_hash ~ '^[0-9a-f]{64}$'::text))$def$),
            ('astral_calculation_windows_scope_hash_check', $def$CHECK ((scope_hash ~ '^[0-9a-f]{64}$'::text))$def$),
            ('astral_calculation_windows_secret_hash_check', $def$CHECK ((secret_hash ~ '^[0-9a-f]{64}$'::text))$def$),
            ('astral_calculation_windows_state_check', $def$CHECK ((state = ANY (ARRAY['received'::text, 'running'::text, 'completed'::text, 'invalidated'::text, 'expired'::text])))$def$),
            ('ck_calculation_windows_dates', $def$CHECK (((touched_at <= expires_at) AND (expires_at <= purge_at)))$def$),
            ('ck_calculation_windows_contents', $def$CHECK ((((state = ANY (ARRAY['received'::text, 'running'::text, 'completed'::text])) AND (versions_json IS NOT NULL) AND (provenance_json IS NOT NULL)) OR ((state = ANY (ARRAY['invalidated'::text, 'expired'::text])) AND (versions_json IS NULL) AND (provenance_json IS NULL) AND (aggregate_json IS NULL) AND (stored_bytes = 0) AND (cursor = 0))))$def$),
            ('astral_calculation_windows_pkey', $def$PRIMARY KEY (id)$def$),
            ('uq_calculation_windows_scope_key', $def$UNIQUE (scope_hash, key_hash)$def$)
        ) expected(name, definition)
        WHERE NOT EXISTS (
            SELECT 1 FROM pg_constraint c
            WHERE c.conrelid = 'public.astral_calculation_windows'::regclass
              AND c.conname = expected.name AND c.convalidated
              AND regexp_replace(pg_get_constraintdef(c.oid), '\s+', ' ', 'g') = expected.definition
        )
    ) THEN RETURN false; END IF;

    IF EXISTS (
        SELECT 1 FROM (VALUES
            ('astral_calculation_windows', 'ck_calculation_windows_contents', 'c'),
            ('astral_calculation_windows', 'ck_calculation_windows_dates', 'c'),
            ('astral_calculation_windows', 'uq_calculation_windows_scope_key', 'u'),
            ('llm_jobs', 'llm_jobs_pkey', 'p'),
            ('llm_jobs', 'llm_jobs_run_id_key', 'u'),
            ('llm_jobs', 'llm_jobs_service_code_fkey', 'f'),
            ('llm_jobs', 'llm_jobs_generation_run_id_fkey', 'f'),
            ('llm_protected_run_ids', 'llm_protected_run_ids_pkey', 'p')
        ) expected(tab, name, kind)
        WHERE NOT EXISTS (
            SELECT 1 FROM pg_constraint c
            WHERE c.conrelid = to_regclass(format('public.%I', expected.tab))
              AND c.conname = expected.name AND c.contype::text = expected.kind AND c.convalidated
        )
    ) OR EXISTS (
        SELECT 1 FROM (VALUES
            ('ix_calculation_windows_expiry', ARRAY['expires_at', 'id']),
            ('ix_calculation_windows_purge', ARRAY['purge_at', 'id']),
            ('ix_calculation_windows_scope', ARRAY['scope_hash'])
        ) expected(name, columns)
        WHERE NOT EXISTS (
            SELECT 1 FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid
            WHERE i.indrelid = 'public.astral_calculation_windows'::regclass
              AND c.relname = expected.name AND i.indisvalid AND i.indisready AND NOT i.indisunique
              AND i.indpred IS NULL AND i.indexprs IS NULL
              AND ARRAY(SELECT pg_get_indexdef(i.indexrelid, n, true)
                        FROM generate_series(1, i.indnkeyatts) n) = expected.columns
        )
    ) THEN RETURN false; END IF;

    IF EXISTS (
        SELECT 1 FROM pg_attribute a
        LEFT JOIN pg_attrdef d ON d.adrelid = a.attrelid AND d.adnum = a.attnum
        WHERE a.attrelid = 'public.llm_jobs'::regclass
          AND a.attname IN ('job_contract_version', 'resume_secret_hash', 'lease_token',
                            'lease_owner', 'lease_run_id', 'progress_json')
          AND pg_get_expr(d.adbin, d.adrelid) IS DISTINCT FROM
              CASE WHEN a.attname = 'lease_token' THEN '0' END
    ) OR EXISTS (
        SELECT 1 FROM pg_index i
        WHERE i.indrelid = 'public.llm_jobs'::regclass AND i.indisunique
          AND i.indpred IS NULL AND i.indnkeyatts = 2 AND i.indexprs IS NULL
          AND ARRAY(SELECT pg_get_indexdef(i.indexrelid, n, true)
                    FROM generate_series(1, i.indnkeyatts) n ORDER BY 1)
              = ARRAY['idempotency_key','tenant_id']
    ) OR (SELECT count(*) FROM pg_attribute
          WHERE attrelid = 'public.llm_protected_run_ids'::regclass
            AND attnum > 0 AND NOT attisdropped) <> 1
      OR EXISTS (SELECT 1 FROM pg_constraint
          WHERE conrelid = 'public.llm_protected_run_ids'::regclass AND contype = 'f')
    THEN RETURN false; END IF;

    IF EXISTS (
        SELECT 1 FROM (VALUES
            ('chk_llm_jobs_lease_token', $def$CHECK ((lease_token >= 0))$def$),
            ('chk_llm_jobs_lease', $def$CHECK ((((status = 'running'::text) AND (lease_token > 0) AND (lease_owner IS NOT NULL) AND (btrim(lease_owner) <> ''::text) AND (lease_run_id IS NOT NULL) AND (stale_after IS NOT NULL)) OR ((status <> 'running'::text) AND (lease_owner IS NULL) AND (lease_run_id IS NULL))))$def$),
            ('chk_llm_jobs_scope', $def$CHECK ((((job_contract_version IS NULL) AND (resume_secret_hash IS NULL)) OR ((job_contract_version IS NOT NULL) AND (job_contract_version = 'integration_job_request_v2'::text) AND (resume_secret_hash IS NOT NULL) AND (resume_secret_hash ~ '^[0-9a-f]{64}$'::text))))$def$),
            ('chk_llm_jobs_progress', $def$CHECK (((progress_json IS NULL) OR CASE WHEN ((status = ANY (ARRAY['queued'::text, 'running'::text])) AND (jsonb_typeof(progress_json) = 'object'::text) AND (((progress_json - 'cursor'::text) - 'total'::text) = '{}'::jsonb) AND (jsonb_typeof((progress_json -> 'cursor'::text)) = 'number'::text) AND (jsonb_typeof((progress_json -> 'total'::text)) = 'number'::text) AND ((progress_json ->> 'cursor'::text) ~ '^[0-9]+$'::text) AND ((progress_json ->> 'total'::text) ~ '^[0-9]+$'::text)) THEN ((((progress_json ->> 'cursor'::text))::numeric > (0)::numeric) AND (((progress_json ->> 'cursor'::text))::numeric < ((progress_json ->> 'total'::text))::numeric)) ELSE false END))$def$)
        ) expected(name, definition)
        WHERE NOT EXISTS (
            SELECT 1 FROM pg_constraint c WHERE c.conrelid = 'public.llm_jobs'::regclass
              AND c.conname = expected.name AND c.contype = 'c' AND c.convalidated
              AND regexp_replace(pg_get_constraintdef(c.oid), '\s+', ' ', 'g') = expected.definition
        )
    ) THEN RETURN false; END IF;

    IF EXISTS (
        SELECT 1 FROM (VALUES
            ('uq_llm_jobs_legacy_scope', $def$CREATE UNIQUE INDEX uq_llm_jobs_legacy_scope ON public.llm_jobs USING btree (tenant_id, idempotency_key) WHERE (job_contract_version IS NULL)$def$),
            ('uq_llm_jobs_protected_scope', $def$CREATE UNIQUE INDEX uq_llm_jobs_protected_scope ON public.llm_jobs USING btree (tenant_id, api_key_id, resume_secret_hash, idempotency_key) WHERE (job_contract_version IS NOT NULL)$def$)
        ) expected(name, definition)
        WHERE NOT EXISTS (
            SELECT 1 FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid
            WHERE i.indrelid = 'public.llm_jobs'::regclass AND c.relname = expected.name
              AND i.indisvalid AND i.indisready AND i.indisunique
              AND pg_get_indexdef(i.indexrelid) = expected.definition
        )
    ) THEN RETURN false; END IF;

    IF (SELECT count(*) FROM public.llm_integration_services) <> jsonb_array_length(expected_catalog)
       OR EXISTS (
           SELECT 1 FROM jsonb_array_elements(expected_catalog) expected(row)
           LEFT JOIN public.llm_integration_services actual
             ON actual.service_code = expected.row->>'service_code'
           WHERE actual.service_code IS NULL OR EXISTS (
               SELECT 1 FROM jsonb_each(expected.row) field(key, value)
               WHERE to_jsonb(actual)->field.key IS DISTINCT FROM field.value
           )
       ) THEN RETURN false; END IF;
    IF EXISTS (
        SELECT 1 FROM public.llm_jobs j
        JOIN public.llm_integration_services s USING (service_code)
        WHERE s.orchestration_mode <> 'interpretation_only' AND (
            NOT EXISTS (SELECT 1 FROM public.llm_protected_run_ids p WHERE p.run_id = j.run_id)
            OR (j.generation_run_id IS NOT NULL AND NOT EXISTS (
                SELECT 1 FROM public.llm_protected_run_ids p WHERE p.run_id = j.generation_run_id))
            OR (j.lease_run_id IS NOT NULL AND NOT EXISTS (
                SELECT 1 FROM public.llm_protected_run_ids p WHERE p.run_id = j.lease_run_id))
        )
    ) THEN RETURN false; END IF;
    RETURN true;
EXCEPTION WHEN OTHERS THEN
    RETURN false;
END $admission$;
