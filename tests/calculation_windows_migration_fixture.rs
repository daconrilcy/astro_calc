use super::{python, run, success, Database};

fn schema(db: &Database) -> String {
    db.sql("SELECT jsonb_build_array(
        (SELECT jsonb_agg(jsonb_build_array(attname, format_type(atttypid, atttypmod), attnotnull, attidentity) ORDER BY attname)
         FROM pg_attribute WHERE attrelid='public.astral_calculation_windows'::regclass AND attnum>0 AND NOT attisdropped),
        (SELECT jsonb_agg(pg_get_constraintdef(oid) ORDER BY pg_get_constraintdef(oid))
         FROM pg_constraint WHERE conrelid='public.astral_calculation_windows'::regclass),
        (SELECT jsonb_agg(indexdef ORDER BY indexname) FROM pg_indexes
         WHERE schemaname='public' AND tablename='astral_calculation_windows'))")
}

pub(super) fn verify(container: &str, nonce: u128, fresh: &Database, revision: &str) {
    let old = Database::create(container, "windows005", nonce);
    let install =
        "import sys; sys.path.insert(0,'scripts'); import import_json_db_to_postgres as m; \
        files=m.migration_files(); m.migration_files=lambda: files[:4]; \
        m.target_psql(sys.argv[1],sys.argv[2],'postgres',m.installation_sql(None,'005'))";
    success(run(
        python().args(["-B", "-c", install, container, &old.name])
    ));
    assert_eq!(
        old.sql("SELECT revision FROM astral_calculation_schema_revisions"),
        "005"
    );
    assert_eq!(
        old.sql("SELECT to_regclass('public.astral_calculation_windows') IS NULL"),
        "t"
    );

    let fail = "import sys; sys.path.insert(0,'scripts'); import import_json_db_to_postgres as m; \
        s=m.installation_sql('005',sys.argv[3],admission_closed=True); \
        m.target_psql(sys.argv[1],sys.argv[2],'postgres',s.replace('COMMIT;','SELECT 1/0; COMMIT;'))";
    assert!(
        !run(python().args(["-B", "-c", fail, container, &old.name, revision]))
            .status
            .success()
    );
    assert_eq!(
        old.sql("SELECT revision FROM astral_calculation_schema_revisions"),
        "005"
    );
    assert_eq!(
        old.sql("SELECT to_regclass('public.astral_calculation_windows') IS NULL"),
        "t"
    );
    success(old.migrate(revision, &["--admission-closed"]));
    assert_eq!(schema(fresh), schema(&old));
    success(old.migrate(revision, &[]));
    success(old.migrate(revision, &["--verify-only"]));
    old.sql(
        "ALTER TABLE astral_calculation_windows DROP CONSTRAINT ck_calculation_windows_contents",
    );
    assert!(!old.migrate(revision, &["--verify-only"]).status.success());
    old.sql("DROP TABLE astral_calculation_windows");
    assert!(!old.migrate(revision, &["--verify-only"]).status.success());
}
