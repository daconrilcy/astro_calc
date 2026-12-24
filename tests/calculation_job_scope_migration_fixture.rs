use super::{success, Database};

const GENERATION_SCHEMA: &str =
    include_str!("../astral_llm/crates/astral_llm_infra/sql/llm_generation_runs.sql");
const JOB_MIGRATION: &str =
    include_str!("../astral_llm/crates/astral_llm_infra/sql/007_calculation_job_scope.sql");

fn legacy_database(container: &str, nonce: u128, suffix: &str) -> Database {
    let db = Database::create(container, suffix, nonce);
    success(db.migrate("006", &[]));
    db.sql(
        "UPDATE llm_integration_services
           SET service_request_contract = 'integration_job_request_v1',
               service_response_contract = 'integration_job_status_v1'
           WHERE service_request_contract = 'integration_job_request_v2'",
    );
    db
}

fn legacy_snapshot(db: &Database) -> String {
    db.sql(
        "SELECT jsonb_agg(to_jsonb(j) - 'job_contract_version' - 'resume_secret_hash'
                    - 'lease_token' - 'lease_owner' - 'lease_run_id' - 'progress_json'
                    ORDER BY job_id) FROM llm_jobs j",
    )
}

fn seed_legacy_jobs(db: &Database) {
    let job_table = JOB_MIGRATION
        .split("ALTER TABLE public.llm_jobs")
        .next()
        .unwrap();
    db.sql(GENERATION_SCHEMA);
    db.sql(job_table);
    db.sql(
        "ALTER TABLE llm_jobs ADD UNIQUE (tenant_id, idempotency_key);
         INSERT INTO llm_generation_runs
           (id, product_code, astro_contract_version, output_schema_version, prompt_family,
            prompt_version, provider_requested, model_requested, status, safety_status, input_hash)
         SELECT md5('generation:' || service_code)::uuid, 'test', 'test', 'test', 'test',
                'test', 'test', 'test', 'completed', 'safe', 'hash'
         FROM llm_integration_services;
         INSERT INTO llm_jobs
           (run_id, service_code, api_key_id, idempotency_key, idempotency_payload_hash,
            request_payload_hash, status, request_json, generation_run_id)
         SELECT md5('job:' || service_code)::uuid, service_code, 'key', service_code, 'hash',
                'hash', 'completed', '{}', md5('generation:' || service_code)::uuid
         FROM llm_integration_services",
    );
}

fn assert_scopes(db: &Database) {
    db.rejects(
        "UPDATE llm_jobs SET job_contract_version = 'integration_job_request_v2'
         WHERE service_code = 'natal_light'",
    );
    db.rejects(
        "UPDATE llm_jobs SET job_contract_version = 'integration_job_request_v2',
           resume_secret_hash = repeat('A', 64) WHERE service_code = 'natal_light'",
    );
    db.rejects(
        "UPDATE llm_jobs SET resume_secret_hash = repeat('a', 64)
         WHERE service_code = 'natal_light'",
    );
    db.sql(
        "INSERT INTO llm_jobs
           (run_id, service_code, tenant_id, api_key_id, idempotency_key,
            idempotency_payload_hash, request_payload_hash, status, request_json,
            job_contract_version, resume_secret_hash)
         SELECT gen_random_uuid(), 'natal_light', 'default', key, 'shared',
                'hash', 'hash', 'completed', '{}', 'integration_job_request_v2', repeat('a', 64)
         FROM (VALUES ('key1'), ('key2')) keys(key)",
    );
    db.rejects(
        "INSERT INTO llm_jobs
           (run_id, service_code, tenant_id, api_key_id, idempotency_key,
            idempotency_payload_hash, request_payload_hash, status, request_json,
            job_contract_version, resume_secret_hash)
         VALUES (gen_random_uuid(), 'natal_light', 'default', 'key1', 'shared',
                 'hash', 'hash', 'completed', '{}', 'integration_job_request_v2', repeat('a', 64))",
    );
}

pub(super) fn verify(container: &str, nonce: u128, revision: &str) {
    let absent = legacy_database(container, nonce, "jobs_absent");
    success(absent.migrate(revision, &["--admission-closed"]));
    success(absent.migrate(revision, &["--verify-only"]));
    assert_eq!(
        absent.sql(
            "SELECT count(*) FROM pg_tables WHERE schemaname = 'public'
             AND tablename IN ('llm_generation_runs', 'llm_generation_payloads',
               'llm_generation_prompt_traces', 'llm_jobs', 'llm_protected_run_ids')",
        ),
        "5"
    );

    let historical = legacy_database(container, nonce, "jobs_historical");
    seed_legacy_jobs(&historical);
    let before = legacy_snapshot(&historical);
    historical.sql("UPDATE llm_jobs SET status = 'queued' WHERE service_code = 'natal_light'");
    assert!(!historical
        .migrate(revision, &["--admission-closed"])
        .status
        .success());
    historical.sql("UPDATE llm_jobs SET status = 'completed' WHERE service_code = 'natal_light'");
    success(historical.migrate(revision, &["--admission-closed"]));
    assert!(before == legacy_snapshot(&historical));
    assert_eq!(
        historical.sql("SELECT count(*) FROM llm_protected_run_ids"),
        "22"
    );
    success(historical.migrate(revision, &["--verify-only"]));
    success(historical.migrate(revision, &[]));
    historical.sql("DELETE FROM llm_protected_run_ids WHERE run_id = (SELECT min(run_id::text)::uuid FROM llm_protected_run_ids)");
    assert!(!historical
        .migrate(revision, &["--verify-only"])
        .status
        .success());
    historical.sql(
        "INSERT INTO llm_protected_run_ids
         SELECT run_id FROM llm_jobs WHERE job_contract_version IS NULL
           AND service_code NOT LIKE '%_from_payload'
         UNION
         SELECT generation_run_id FROM llm_jobs WHERE job_contract_version IS NULL
           AND service_code NOT LIKE '%_from_payload' AND generation_run_id IS NOT NULL
         ON CONFLICT DO NOTHING",
    );
    success(historical.migrate(revision, &["--verify-only"]));
    historical
        .sql("CREATE UNIQUE INDEX unexpected_legacy ON llm_jobs (idempotency_key, tenant_id)");
    assert!(!historical
        .migrate(revision, &["--verify-only"])
        .status
        .success());
    historical.sql("DROP INDEX unexpected_legacy");
    success(historical.migrate(revision, &["--verify-only"]));
    assert_scopes(&historical);
}
