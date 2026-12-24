use super::{python, run, success, Database};

fn snapshot(db: &Database) -> String {
    db.sql(
        "SELECT jsonb_agg(to_jsonb(j) - 'lease_token' - 'lease_owner' - 'lease_run_id'
                    - 'progress_json' ORDER BY job_id) FROM llm_jobs j",
    )
}

fn seed(db: &Database) {
    db.sql(
        "INSERT INTO llm_jobs
           (run_id, service_code, api_key_id, idempotency_key, idempotency_payload_hash,
            request_payload_hash, status, request_json, stale_after)
         SELECT md5('job:' || service_code)::uuid, service_code, 'key', service_code,
                'hash', 'hash', 'completed', '{}', now()
         FROM llm_integration_services;
         INSERT INTO llm_protected_run_ids
         SELECT run_id FROM llm_jobs JOIN llm_integration_services USING (service_code)
         WHERE orchestration_mode <> 'interpretation_only'",
    );
}

fn assert_rollback(db: &Database, revision: &str) {
    let script = r#"
import sys
sys.path.insert(0, 'scripts')
import import_json_db_to_postgres as m
sql = m.installation_sql('007', sys.argv[3], admission_closed=True)
m.target_psql(sys.argv[1], sys.argv[2], 'postgres', sql.replace('COMMIT;', 'SELECT 1/0; COMMIT;'))
"#;
    let output = run(python().args(["-B", "-c", script, &db.container, &db.name, revision]));
    assert!(!output.status.success());
    assert_eq!(
        db.sql("SELECT revision FROM astral_calculation_schema_revisions"),
        "007"
    );
    assert_eq!(
        db.sql("SELECT count(*) FROM information_schema.columns WHERE table_name = 'llm_jobs' AND column_name = 'lease_token'"),
        "0"
    );
}

fn assert_lease_constraints(db: &Database, revision: &str) {
    db.rejects("UPDATE llm_jobs SET status = 'running' WHERE service_code = 'natal_light'");
    db.rejects("UPDATE llm_jobs SET lease_token = -1 WHERE service_code = 'natal_light'");
    db.rejects("UPDATE llm_jobs SET lease_owner = 'worker' WHERE service_code = 'natal_light'");
    db.sql(
        "UPDATE llm_jobs SET status = 'queued', progress_json = '{\"cursor\":1,\"total\":2}'
         WHERE service_code = 'natal_light'",
    );
    for progress in [
        r#"{}"#,
        r#"{"cursor":0,"total":2}"#,
        r#"{"cursor":2,"total":2}"#,
        r#"{"cursor":1.5,"total":2}"#,
        r#"{"cursor":1,"total":2,"result":{}}"#,
        r#"{"cursor":"1","total":2}"#,
    ] {
        db.rejects(&format!(
            "UPDATE llm_jobs SET progress_json = '{progress}' WHERE service_code = 'natal_light'"
        ));
    }
    db.rejects("UPDATE llm_jobs SET status = 'completed' WHERE service_code = 'natal_light'");
    db.sql(
        "UPDATE llm_jobs SET status = 'running', lease_token = 1, lease_owner = 'worker',
           job_contract_version = 'integration_job_request_v2', resume_secret_hash = repeat('a', 64),
           lease_run_id = gen_random_uuid(), stale_after = now() + interval '1 minute'
         WHERE service_code = 'natal_light'",
    );
    let missing_reservation = db.migrate(revision, &["--verify-only"]);
    assert!(!missing_reservation.status.success());
    assert!(String::from_utf8_lossy(&missing_reservation.stderr).contains("Identifiant de prise prot"));
    db.sql(
        "INSERT INTO llm_protected_run_ids SELECT lease_run_id FROM llm_jobs
         WHERE service_code = 'natal_light'",
    );
    success(db.migrate(revision, &["--verify-only"]));
    db.sql(
        "UPDATE llm_jobs SET status = 'completed', lease_owner = NULL, lease_run_id = NULL,
           progress_json = NULL WHERE service_code = 'natal_light'",
    );
}

pub(super) fn verify(container: &str, nonce: u128, revision: &str) {
    let db = Database::create(container, "lease_history", nonce);
    success(db.migrate("007", &[]));
    seed(&db);
    let before = snapshot(&db);
    assert_rollback(&db, revision);
    assert!(before == snapshot(&db));
    db.sql("UPDATE llm_jobs SET status = 'queued' WHERE service_code = 'natal_light'");
    assert!(!db
        .migrate(revision, &["--admission-closed"])
        .status
        .success());
    db.sql("UPDATE llm_jobs SET status = 'completed' WHERE service_code = 'natal_light'");
    success(db.migrate(revision, &["--admission-closed"]));
    assert!(before == snapshot(&db));
    assert_eq!(
        db.sql("SELECT count(*) FROM llm_jobs WHERE lease_token = 0"),
        "16"
    );
    success(db.migrate(revision, &["--verify-only"]));
    success(db.migrate(revision, &[]));
    assert_lease_constraints(&db, revision);
}
