-- Operational state is created exclusively by this migration on both fresh and upgraded databases.
CREATE TABLE IF NOT EXISTS public.astral_calculation_windows (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    scope_hash text NOT NULL CHECK (scope_hash ~ '^[0-9a-f]{64}$'),
    key_hash text NOT NULL CHECK (key_hash ~ '^[0-9a-f]{64}$'),
    secret_hash text CHECK (secret_hash ~ '^[0-9a-f]{64}$'),
    identity_hash text NOT NULL CHECK (identity_hash ~ '^[0-9a-f]{64}$'),
    versions_json jsonb,
    provenance_json jsonb,
    state text NOT NULL CHECK (state IN ('received','running','completed','invalidated','expired')),
    cursor bigint NOT NULL DEFAULT 0 CHECK (cursor >= 0),
    revision bigint NOT NULL DEFAULT 0 CHECK (revision >= 0),
    aggregate_json jsonb,
    stored_bytes bigint NOT NULL DEFAULT 0 CHECK (stored_bytes >= 0),
    touched_at timestamptz NOT NULL,
    expires_at timestamptz NOT NULL,
    purge_at timestamptz NOT NULL,
    CONSTRAINT uq_calculation_windows_scope_key UNIQUE (scope_hash, key_hash),
    CONSTRAINT ck_calculation_windows_dates CHECK (touched_at <= expires_at AND expires_at <= purge_at),
    CONSTRAINT ck_calculation_windows_contents CHECK (
        (state IN ('received','running','completed') AND versions_json IS NOT NULL AND provenance_json IS NOT NULL)
        OR (state IN ('invalidated','expired') AND versions_json IS NULL AND provenance_json IS NULL
            AND aggregate_json IS NULL AND stored_bytes = 0 AND cursor = 0)
    )
);
CREATE INDEX IF NOT EXISTS ix_calculation_windows_expiry ON public.astral_calculation_windows (expires_at, id);
CREATE INDEX IF NOT EXISTS ix_calculation_windows_purge ON public.astral_calculation_windows (purge_at, id);
CREATE INDEX IF NOT EXISTS ix_calculation_windows_scope ON public.astral_calculation_windows (scope_hash);
