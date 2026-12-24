use super::{python, run, success, Database};

fn operation(db: &Database, arguments: &[&str]) -> std::process::Output {
    let mut command = python();
    command.args([
        "-B",
        "scripts/import_json_db_to_postgres.py",
        "--container",
        &db.container,
        "--database",
        &db.name,
        "--user",
        "postgres",
        "--admission-closed",
    ]);
    run(command.args(arguments))
}

pub(super) fn verify(container: &str, nonce: u128) {
    let db = Database::create(container, "admission", nonce);
    success(db.migrate("008", &[]));
    db.sql("SELECT nextval(pg_get_serial_sequence('astral_chart_calculations', 'id'))");
    assert_eq!(
        success(operation(&db, &["--read-chart-id-high-water"])),
        "1"
    );
    success(operation(&db, &["--reserve-chart-ids", "12"]));
    success(operation(&db, &["--reserve-chart-ids", "12"]));
    assert_eq!(
        success(operation(&db, &["--read-chart-id-high-water"])),
        "12"
    );
    assert_eq!(
        db.sql("SELECT last_value, is_called FROM astral_chart_calculations_id_seq"),
        "13|f"
    );
    db.sql(
        "DO $test$ BEGIN
           BEGIN
             INSERT INTO astral_chart_calculations
               (id, reference_version_id, chart_type, status, input_hash, idempotency_key,
                execution_attempt, input_data_json, started_at, heartbeat_at)
             VALUES (10, 1, 'natal', 'running', 'test', 'admission-reserved',
                     1, '{}', now(), now());
             RAISE EXCEPTION 'Réservation absente' USING ERRCODE = 'P0002';
           EXCEPTION WHEN SQLSTATE 'P0001' THEN
             IF SQLERRM <> 'Chart identifier is reserved for a retired generation' THEN RAISE; END IF;
           END;
         END $test$",
    );
    assert!(!operation(&db, &["--reserve-chart-ids", "2147483647"])
        .status
        .success());
    success(db.migrate("009", &["--admission-closed"]));
    success(db.migrate("009", &["--verify-only"]));
    assert_eq!(
        db.sql("SELECT high_water FROM astral_calculation_id_reservations"),
        "12"
    );
    assert_drift(&db);
}

fn assert_drift(db: &Database) {
    let refused = || assert!(!db.migrate("009", &["--verify-only"]).status.success());
    db.sql(
        "ALTER TABLE astral_chart_calculations DISABLE TRIGGER astral_chart_id_reservation_guard",
    );
    refused();
    db.sql(
        "ALTER TABLE astral_chart_calculations ENABLE TRIGGER astral_chart_id_reservation_guard",
    );
    db.sql("UPDATE llm_integration_services SET supports_mercure = true WHERE service_code = 'natal_basic'");
    refused();
    db.sql("UPDATE llm_integration_services SET supports_mercure = false WHERE service_code = 'natal_basic'");
    db.sql("ALTER TABLE llm_generation_prompt_traces RENAME COLUMN messages_json TO missing_messages_json");
    refused();
    db.sql("ALTER TABLE llm_generation_prompt_traces RENAME COLUMN missing_messages_json TO messages_json");
    db.sql(
        "ALTER TABLE llm_jobs DROP CONSTRAINT chk_llm_jobs_lease;
            ALTER TABLE llm_jobs ADD CONSTRAINT chk_llm_jobs_lease CHECK (true)",
    );
    refused();
    db.sql(include_str!(
        "../astral_llm/crates/astral_llm_infra/sql/008_calculation_job_lease.sql"
    ));
    success(db.migrate("009", &["--verify-only"]));
    db.sql("CREATE UNIQUE INDEX unexpected_legacy ON llm_jobs (idempotency_key, tenant_id)");
    refused();
    db.sql("DROP INDEX unexpected_legacy");
    db.sql("ALTER TABLE astral_calculation_windows ALTER COLUMN cursor SET DEFAULT 1");
    refused();
    db.sql("ALTER TABLE astral_calculation_windows ALTER COLUMN cursor SET DEFAULT 0");
    success(db.migrate("009", &["--verify-only"]));

    db.sql(
        "INSERT INTO llm_jobs(run_id, service_code, api_key_id, idempotency_key,
            idempotency_payload_hash, request_payload_hash, status, request_json)
         VALUES(gen_random_uuid(), 'natal_light', 'admission-test', 'admission-test',
                'x', 'x', 'queued', '{}')",
    );
    assert!(!operation(db, &["--reserve-chart-ids", "14"])
        .status
        .success());
    assert!(!operation(db, &["--read-chart-id-high-water"])
        .status
        .success());
    db.sql("ALTER TABLE llm_jobs DROP COLUMN lease_run_id CASCADE");
    refused();
}
