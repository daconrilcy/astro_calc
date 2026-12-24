use super::{success, Database};

fn assert_coherence(db: &Database) {
    let update = "UPDATE astral_calculated_aspects SET phase_state = {phase}, \
                  is_applying = {applying}, is_exact = {exact} WHERE id = 1";
    for (phase, applying, exact) in [
        ("'applying'", "true", "false"),
        ("'separating'", "false", "false"),
        ("'exact'", "NULL", "true"),
        ("'indeterminate'", "NULL", "false"),
    ] {
        let statement = update
            .replace("{phase}", phase)
            .replace("{applying}", applying)
            .replace("{exact}", exact);
        db.sql(&format!("BEGIN; {statement}; ROLLBACK;"));
    }
    for (phase, applying, exact) in [
        ("NULL", "NULL", "false"),
        ("'applying'", "NULL", "false"),
        ("'separating'", "true", "false"),
        ("'exact'", "false", "true"),
        ("'indeterminate'", "false", "false"),
        ("'indeterminate'", "NULL", "true"),
        ("'out_of_orb'", "false", "false"),
    ] {
        db.rejects(
            &update
                .replace("{phase}", phase)
                .replace("{applying}", applying)
                .replace("{exact}", exact),
        );
    }
}

pub(super) fn verify(container: &str, nonce: u128, fresh: &Database) {
    let historical = Database::create(container, "phase003", nonce);
    let script = r#"
import sys
sys.path.insert(0, 'scripts')
import import_json_db_to_postgres as m
files = m.migration_files()
m.migration_files = lambda: files[:2]
m.target_psql(sys.argv[1], sys.argv[2], 'postgres', m.installation_sql(None, '003'))
m.target_psql(sys.argv[1], sys.argv[2], 'postgres', """
ALTER TABLE astral_calculated_aspects DROP CONSTRAINT ck_astral_calculated_aspects_phase_state_enum;
ALTER TABLE astral_calculated_aspects ADD CONSTRAINT ck_astral_calculated_aspects_phase_state_enum
    CHECK (phase_state IN ('applying', 'exact', 'separating', 'out_of_orb'));
DELETE FROM astral_projection_label_definitions WHERE label_family = 'phase' AND label_code = 'indeterminate';
""")
"#;
    success(super::run(super::python().args([
        "-B",
        "-c",
        script,
        container,
        &historical.name,
    ])));
    historical.sql("INSERT INTO astral_chart_calculations (id, reference_version_id, chart_type, status, input_hash, idempotency_key, execution_attempt, input_data_json, started_at, heartbeat_at) VALUES (1, 1, 'natal', 'running', 'test', 'phase-test', 1, '{}', now(), now());
        INSERT INTO astral_calculated_aspects (id, chart_calculation_id, source_chart_object_id, target_chart_object_id, aspect_id, orb_deg, phase_state, is_applying, is_exact) VALUES
          (1, 1, 1, 2, 1, 0, 'exact', false, false),
          (2, 1, 1, 3, 1, 0, 'exact', false, true)");
    let snapshot = "SELECT jsonb_agg(to_jsonb(a) ORDER BY id) FROM astral_calculated_aspects a";
    let before = historical.sql(snapshot);
    assert!(!historical.migrate("004", &[]).status.success());
    assert_eq!(historical.sql("SELECT count(*) FROM astral_projection_label_definitions WHERE label_family = 'phase' AND label_code = 'indeterminate'"), "0");
    success(historical.migrate("004", &["--admission-closed"]));
    assert_eq!(historical.sql("SELECT count(*) FROM astral_projection_label_definitions WHERE label_family = 'phase' AND label_code = 'indeterminate' AND is_active"), "1");
    assert_eq!(before, historical.sql(snapshot));
    assert_coherence(&historical);
    success(historical.migrate("004", &["--verify-only"]));
    assert_eq!(fresh.sql("SELECT astral_projection_catalog_ready()"), "t");
    historical.sql("DELETE FROM astral_projection_label_definitions WHERE label_family = 'phase' AND label_code = 'indeterminate'");
    assert!(!historical
        .migrate("004", &["--verify-only"])
        .status
        .success());

    let rollback = Database::create(container, "phase_rollback", nonce);
    success(super::run(super::python().args([
        "-B",
        "-c",
        script,
        container,
        &rollback.name,
    ])));
    let failure = super::run(super::python().args(["-B", "-c", "import sys; sys.path.insert(0,'scripts'); import import_json_db_to_postgres as m; files=m.migration_files(); m.migration_files=lambda: files[:3]; s=m.installation_sql('003','004',admission_closed=True); m.target_psql(sys.argv[1],sys.argv[2],'postgres',s.replace('COMMIT;', 'SELECT 1/0; COMMIT;'))", container, &rollback.name]));
    assert!(!failure.status.success());
    assert_eq!(
        rollback.sql("SELECT revision FROM astral_calculation_schema_revisions"),
        "003"
    );
    assert_eq!(rollback.sql("SELECT count(*) FROM pg_constraint WHERE conname = 'ck_calculated_aspect_phase_coherence'"), "0");

    // A changed global value on 003 must not become the published 004 value.
    rollback.sql("UPDATE astral_accidental_dignity_condition_definitions SET score_delta = 0.2 WHERE condition_code = 'angular_house'");
    assert!(!rollback
        .migrate("004", &["--admission-closed"])
        .status
        .success());
    assert_eq!(
        rollback.sql("SELECT revision FROM astral_calculation_schema_revisions"),
        "003"
    );
    rollback.sql("UPDATE astral_accidental_dignity_condition_definitions SET score_delta = 0.25 WHERE condition_code = 'angular_house'");
    success(rollback.migrate("004", &["--admission-closed"]));
    for statement in [
        "UPDATE astral_accidental_dignity_condition_definitions SET score_delta = 0.2 WHERE condition_code = 'angular_house'",
        "UPDATE astral_object_sect_affinities SET is_active = false WHERE object_code = 'sun'",
        "DELETE FROM astral_accidental_condition_triggers WHERE condition_code = 'angular_house'",
        "TRUNCATE astral_accidental_condition_triggers",
        "INSERT INTO astral_accidental_dignity_condition_definitions SELECT * FROM astral_accidental_dignity_condition_definitions LIMIT 1",
    ] {
        fresh.rejects(statement);
    }
}
