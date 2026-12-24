use super::{success, Database};

fn historical_004(container: &str, nonce: u128) -> Database {
    let db = Database::create(container, "replay004", nonce);
    let script = r#"
import sys
sys.path.insert(0, 'scripts')
import import_json_db_to_postgres as m
files = m.migration_files()
m.migration_files = lambda: files[:3]
m.target_psql(sys.argv[1], sys.argv[2], 'postgres', m.installation_sql(None, '004'))
m.target_psql(sys.argv[1], sys.argv[2], 'postgres', """
ALTER TABLE astral_chart_calculations
    DROP COLUMN fact_version, DROP COLUMN calculation_profile_version_id,
    DROP COLUMN projection_reference_version_id, DROP COLUMN fact_provenance_json;
ALTER TABLE astral_calculated_chart_object_positions DROP COLUMN fact_snapshot_json;
ALTER TABLE astral_calculated_aspects DROP COLUMN fact_snapshot_json;
INSERT INTO astral_chart_calculations
    (id, reference_version_id, chart_type, status, input_hash, idempotency_key,
     execution_attempt, input_data_json, started_at, heartbeat_at)
VALUES (1, 1, 'natal', 'running', 'old', 'old', 1, '{}', now(), now());
INSERT INTO astral_calculated_chart_object_positions
    (id, chart_calculation_id, chart_object_id, zodiacal_reference_system_id,
     coordinate_reference_system_id, sign_id, longitude_deg)
VALUES (1, 1, 1, 1, 1, 1, 359.99999999999994);
INSERT INTO astral_calculated_house_cusps
    (id, chart_calculation_id, house_id, sign_id, longitude_deg)
VALUES (1, 1, 1, 1, 0.0000000000000001);
INSERT INTO astral_calculated_aspects
    (id, chart_calculation_id, source_chart_object_id, target_chart_object_id, aspect_id,
     orb_deg, phase_state, is_applying, is_exact)
VALUES (1, 1, 1, 2, 1, 0.0000000000000001, 'indeterminate', NULL, false);
""")
"#;
    success(super::run(
        super::python().args(["-B", "-c", script, container, &db.name]),
    ));
    db
}

fn historical_snapshot(db: &Database) -> String {
    db.sql(
        "SELECT jsonb_build_array(
            (SELECT to_jsonb(t) - ARRAY['fact_version','calculation_profile_version_id',
              'projection_reference_version_id','fact_provenance_json']
             FROM astral_chart_calculations t WHERE id = 1),
            (SELECT to_jsonb(t) - 'fact_snapshot_json'
             FROM astral_calculated_chart_object_positions t WHERE id = 1),
            (SELECT to_jsonb(t) FROM astral_calculated_house_cusps t WHERE id = 1),
            (SELECT to_jsonb(t) - 'fact_snapshot_json'
             FROM astral_calculated_aspects t WHERE id = 1))",
    )
}

fn check_new_facts(db: &Database) {
    db.sql(
        "INSERT INTO astral_chart_calculations
          (id, reference_version_id, chart_type, status, input_hash, idempotency_key,
           execution_attempt, input_data_json, started_at, heartbeat_at, fact_version,
           calculation_profile_version_id, projection_reference_version_id, fact_provenance_json)
         SELECT 2, p.reference_version_id, 'natal', 'running', 'new', 'new', 1, '{}',
                now(), now(), 'calculated_chart_v2', p.id, r.projection_reference_version_id, '{}'
         FROM astral_calculation_profiles p JOIN astral_calculation_projection_references r
           ON r.calculation_reference_version_id = p.reference_version_id
         WHERE p.code = 'traditional' AND p.reference_version_id = 2",
    );
    db.rejects(
        "UPDATE astral_chart_calculations SET calculation_profile_version_id = NULL WHERE id = 2",
    );
    db.rejects(
        "UPDATE astral_chart_calculations SET projection_reference_version_id = 2 WHERE id = 2",
    );
    db.rejects("UPDATE astral_chart_calculations SET fact_provenance_json = '[]' WHERE id = 2");
    db.rejects(
        "UPDATE astral_calculation_projection_references SET projection_catalog_snapshot_json = '{}'
         WHERE calculation_reference_version_id = 2",
    );
    let roundtrip = "SELECT
        (0.0000000000000001::text::numeric)::float8 = '0.0000000000000001'::float8
        AND (359.99999999999994::text::numeric)::float8 = '359.99999999999994'::float8";
    assert_eq!(db.sql(roundtrip), "t");
    let changed = db.sql(
        "BEGIN;
         UPDATE astral_chart_object_signal_profiles SET source_weight = source_weight + 1
           WHERE reference_version_id = 1 AND id = (
             SELECT min(id) FROM astral_chart_object_signal_profiles WHERE reference_version_id = 1);
         SELECT astral_projection_binding_ready();
         ROLLBACK;",
    );
    assert_eq!(changed, "f");
    let moved = db.sql(
        "BEGIN;
         UPDATE astral_aspect_interpretive_effects SET aspect_profile_id = (
           SELECT id FROM astral_aspect_profiles WHERE reference_version_id = 1
           AND aspect_id = (SELECT id FROM astral_aspects WHERE code = 'sextile'))
         WHERE reference_version_id = 1 AND effect_role = 'intensity_modifier'
           AND aspect_profile_id = (SELECT id FROM astral_aspect_profiles
             WHERE reference_version_id = 1 AND aspect_id = (SELECT id FROM astral_aspects WHERE code = 'conjunction'));
         SELECT astral_projection_catalog_complete(1);
         ROLLBACK;",
    );
    assert_eq!(moved, "f");
}

pub(super) fn verify(container: &str, nonce: u128, fresh: &Database, revision: &str) {
    let db = historical_004(container, nonce);
    let before = historical_snapshot(&db);
    assert!(!db.migrate(revision, &[]).status.success());
    let failure = super::run(super::python().args([
        "-B", "-c",
        "import sys; sys.path.insert(0,'scripts'); import import_json_db_to_postgres as m; s=m.installation_sql('004',sys.argv[3],admission_closed=True); m.target_psql(sys.argv[1],sys.argv[2],'postgres',s.replace('COMMIT;', 'SELECT 1/0; COMMIT;'))",
        container, &db.name, revision,
    ]));
    assert!(!failure.status.success());
    assert_eq!(
        db.sql("SELECT revision FROM astral_calculation_schema_revisions"),
        "004"
    );
    assert_eq!(
        db.sql("SELECT to_regclass('public.astral_calculation_projection_references') IS NULL"),
        "t"
    );
    success(db.migrate(revision, &["--admission-closed"]));
    assert_eq!(before, historical_snapshot(&db));
    success(db.migrate(revision, &[]));
    success(db.migrate(revision, &["--verify-only"]));
    assert_eq!(before, historical_snapshot(&db));
    assert_eq!(db.sql("SELECT astral_projection_binding_ready()"), "t");
    assert_eq!(fresh.sql("SELECT astral_projection_binding_ready()"), "t");
    check_new_facts(&db);
}
