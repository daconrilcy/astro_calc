use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

mod calculation_admission_migration_fixture;
mod calculation_bootstrap_transport;
mod calculation_job_lease_migration_fixture;
mod calculation_job_scope_migration_fixture;
mod calculation_phase_migration_fixture;
mod calculation_profile_fixture;
mod calculation_replay_migration_fixture;
mod calculation_windows_migration_fixture;

fn python() -> Command {
    let mut command = Command::new("python");
    command.current_dir(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap(),
    );
    command
}

fn run(command: &mut Command) -> Output {
    command.output().expect("execute command")
}

fn success(output: Output) -> String {
    assert!(
        output.status.success(),
        "command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn isolated_container() -> String {
    if std::env::var_os("ASTRAL_CALCULATION_BOOTSTRAP_TEST_HOST").is_some() {
        let container = calculation_bootstrap_transport::DIRECT;
        let identity = success(run(calculation_bootstrap_transport::psql(container, "postgres").args([
            "-c", "SELECT current_database() || '|' || current_schema() || '|' || current_user || '|' || current_setting('port')",
        ])));
        assert_eq!(identity, "postgres|public|postgres|5432");
        return container.into();
    }
    let container = std::env::var("ASTRAL_CALCULATION_BOOTSTRAP_CONTAINER")
        .expect("set ASTRAL_CALCULATION_BOOTSTRAP_CONTAINER");
    let port: u16 = std::env::var("ASTRAL_CALCULATION_BOOTSTRAP_PORT")
        .expect("set ASTRAL_CALCULATION_BOOTSTRAP_PORT")
        .parse()
        .expect("valid host port");
    let inspect = success(run(Command::new("docker").args([
        "inspect",
        "--type",
        "container",
        &container,
    ])));
    let data: serde_json::Value = serde_json::from_str(&inspect).expect("docker inspect JSON");
    let info = &data[0];
    assert_eq!(info["Config"]["Labels"]["astral.recette"], "calcul-p1");
    assert_eq!(info["State"]["Running"], true);
    let bindings = info["NetworkSettings"]["Ports"]["5432/tcp"]
        .as_array()
        .expect("published PostgreSQL port");
    assert_eq!(bindings.len(), 1);
    assert_eq!(bindings[0]["HostIp"], "127.0.0.1");
    assert_eq!(bindings[0]["HostPort"], port.to_string());
    std::net::TcpStream::connect(("127.0.0.1", port)).expect("loopback port reachable");
    let identity = success(run(Command::new("docker").args([
        "exec", &container, "psql", "-X", "-q", "-t", "-A", "-v", "ON_ERROR_STOP=1",
        "-U", "postgres", "-d", "postgres", "-c",
        "SELECT current_database() || '|' || current_schema() || '|' || current_user || '|' || current_setting('port')",
    ])));
    assert_eq!(identity, "postgres|public|postgres|5432");
    container
}

struct Database {
    container: String,
    name: String,
}

impl Database {
    fn create(container: &str, suffix: &str, nonce: u128) -> Self {
        let name = format!("p1_test_{}_{}_{}", std::process::id(), nonce, suffix);
        success(run(calculation_bootstrap_transport::psql(
            container, "postgres",
        )
        .args(["-c", &format!("CREATE DATABASE {name}")])));
        Self {
            container: container.to_owned(),
            name,
        }
    }

    fn execute_sql(&self, sql: &str) -> Output {
        run(calculation_bootstrap_transport::psql(&self.container, &self.name).args(["-c", sql]))
    }

    fn sql(&self, sql: &str) -> String {
        success(self.execute_sql(sql))
    }

    fn rejects(&self, sql: &str) {
        let output = self.execute_sql(sql);
        assert!(
            !output.status.success(),
            "SQL unexpectedly succeeded: {sql}"
        );
    }

    fn migrate(&self, revision: &str, options: &[&str]) -> Output {
        if revision != "009" {
            let script = r#"
import sys
sys.path.insert(0, 'scripts')
import import_json_db_to_postgres as m
files = m.migration_files()
revision = sys.argv[sys.argv.index('--expected-revision') + 1]
m.migration_files = lambda: files[:int(revision) - 1]
sys.argv = ['import_json_db_to_postgres.py', *sys.argv[1:]]
m.main()
"#;
            return run(python()
                .args(["-B", "-c", script])
                .args([
                    "--container",
                    &self.container,
                    "--database",
                    &self.name,
                    "--user",
                    "postgres",
                    "--expected-revision",
                    revision,
                ])
                .args(options));
        }
        run(python()
            .args([
                "scripts/import_json_db_to_postgres.py",
                "--container",
                &self.container,
                "--database",
                &self.name,
                "--user",
                "postgres",
                "--expected-revision",
                revision,
            ])
            .args(options))
    }

    fn historical(&self, revision: &str) {
        assert!(matches!(revision, "001" | "002"));
        let script = r#"
import sys
sys.path.insert(0, 'scripts')
import import_json_db_to_postgres as m

migrations = m.migration_files()
checks = m.reference_checks
load_table = m.load_json_table

class HistoricalDirectory:
    def glob(self, pattern):
        return [
            path for path in m.ROOT.joinpath('json_db').glob(pattern)
            if path.stem not in (
                'astral_calculation_profiles', 'astral_calculation_profile_aspects'
            )
        ]

def historical_table(path):
    table = load_table(path)
    if table['name'] == 'astral_reference_versions':
        table['data'] = [row for row in table['data'] if row['id'] != 2]
    else:
        table['data'] = [
            row for row in table['data'] if row.get('reference_version_id') != 2
        ]
    return table

m.DEFAULT_JSON_DIR = HistoricalDirectory()
m.load_json_table = historical_table
m.migration_files = lambda: []
m.reference_checks = lambda strict=True: checks(strict=False)
sql = m.installation_sql(None, '001')
m.target_psql(sys.argv[1], sys.argv[2], 'postgres', sql)
sql = '''
BEGIN;
DELETE FROM public.astral_projection_label_definitions
WHERE label_family IN ('tonal_absence', 'intensity_modifier');
COMMIT;
'''
m.target_psql(sys.argv[1], sys.argv[2], 'postgres', sql)
if sys.argv[3] == '002':
    sql = '''
    BEGIN;
    ''' + migrations[0][1].read_text(encoding='utf-8') + '''
    UPDATE public.astral_calculation_schema_revisions SET revision = '002';
    COMMIT;
    '''
    m.target_psql(sys.argv[1], sys.argv[2], 'postgres', sql)
"#;
        success(run(python().args([
            "-B",
            "-c",
            script,
            &self.container,
            &self.name,
            revision,
        ])));
    }
}

impl Drop for Database {
    fn drop(&mut self) {
        let _ = calculation_bootstrap_transport::psql(&self.container, "postgres")
            .args(["-c", &format!("DROP DATABASE {}", self.name)])
            .output();
    }
}

fn profile_snapshot(db: &Database) -> String {
    let tables = [
        "astral_reference_versions",
        "astral_object_sign_dignities",
        "astral_aspect_definitions",
        "astral_aspect_orb_rules",
        "astral_aspect_orb_rule_inheritance",
        "astral_essential_dignity_rules",
        "astral_accidental_dignity_rules",
        "astral_accidental_dignity_score_weights",
        "astral_dignity_score_profiles",
        "astral_calculation_profiles",
        "astral_calculation_profile_aspects",
    ];
    let entries = tables
        .iter()
        .map(|table| {
            format!(
                "SELECT '{table}' AS name, coalesce(jsonb_agg(v ORDER BY v::text), '[]'::jsonb) AS rows \
                 FROM (SELECT to_jsonb(t) - 'created_at' - 'updated_at' AS v FROM {table} t) s"
            )
        })
        .collect::<Vec<_>>()
        .join(" UNION ALL ");
    db.sql(&format!(
        "SELECT jsonb_object_agg(name, rows) FROM ({entries}) snapshot"
    ))
}

fn legacy_snapshot(db: &Database) -> String {
    let tables = [
        "astral_object_sign_dignities",
        "astral_aspect_definitions",
        "astral_aspect_orb_rules",
        "astral_aspect_orb_rule_inheritance",
        "astral_essential_dignity_rules",
        "astral_accidental_dignity_rules",
    ];
    let entries = tables
        .iter()
        .map(|table| {
            format!(
                "SELECT '{table}' AS name, coalesce(jsonb_agg(v ORDER BY v::text), '[]'::jsonb) AS rows \
                 FROM (SELECT to_jsonb(t) AS v FROM {table} t WHERE reference_version_id = 1) s"
            )
        })
        .collect::<Vec<_>>()
        .join(" UNION ALL ");
    db.sql(&format!(
        "SELECT jsonb_object_agg(name, rows) FROM ({entries}) snapshot"
    ))
}

fn assert_catalog(db: &Database) {
    assert_eq!(db.sql("SELECT astral_calculation_catalog_ready()"), "t");
    let rulers = "SELECT string_agg(s.code || ':' || o.code, ',' ORDER BY s.code)
        FROM astral_calculation_profiles p
        JOIN astral_object_sign_dignities d
          ON d.reference_version_id = p.reference_version_id
         AND d.astral_system_id = p.astral_system_id
        JOIN astral_dignity_type dt ON dt.id = d.astral_dignity_type_id
        JOIN astral_signs s ON s.id = d.astral_sign_id
        JOIN astral_chart_objects o ON o.id = d.chart_object_id
        WHERE p.code = '%s' AND d.is_primary AND dt.code = 'domicile'
          AND p.reference_version_id = (SELECT id FROM astral_reference_versions
            WHERE version = 'calculation_2026_v1')";
    let traditional = "aquarius:saturn,aries:mars,cancer:moon,capricorn:saturn,gemini:mercury,leo:sun,libra:venus,pisces:jupiter,sagittarius:jupiter,scorpio:mars,taurus:venus,virgo:mercury";
    let modern = "aquarius:uranus,aries:mars,cancer:moon,capricorn:saturn,gemini:mercury,leo:sun,libra:venus,pisces:neptune,sagittarius:jupiter,scorpio:pluto,taurus:venus,virgo:mercury";
    assert_eq!(db.sql(&rulers.replace("%s", "traditional")), traditional);
    assert_eq!(db.sql(&rulers.replace("%s", "modern")), modern);
    let aspects = "SELECT string_agg(a.code, ',' ORDER BY a.code)
        FROM astral_calculation_profiles p
        JOIN astral_calculation_profile_aspects pa ON pa.profile_id = p.id
        JOIN astral_aspects a ON a.id = pa.aspect_id
        JOIN astral_aspect_definitions d ON d.aspect_id = a.id
         AND d.reference_version_id = p.reference_version_id
         AND d.astral_system_id = p.astral_system_id
        WHERE p.code = '%s' AND d.is_enabled AND d.is_major
          AND p.reference_version_id = (SELECT id FROM astral_reference_versions
            WHERE version = 'calculation_2026_v1')";
    for school in ["traditional", "modern"] {
        assert_eq!(
            db.sql(&aspects.replace("%s", school)),
            "conjunction,opposition,sextile,square,trine"
        );
    }
    let contexts = "SELECT count(*) FROM (
        SELECT p.id, a.aspect_id, c.context
        FROM astral_calculation_profiles p
        JOIN astral_calculation_profile_aspects a ON a.profile_id = p.id
        CROSS JOIN (VALUES ('transit_to_natal'), ('sky_to_sky')) c(context)
        JOIN astral_aspect_orb_rules r ON r.reference_version_id = p.reference_version_id
         AND r.astral_system_id = p.astral_system_id AND r.aspect_id = a.aspect_id
         AND r.calculation_context = c.context AND r.is_enabled
         AND r.source_body_type = 'any' AND r.target_body_type = 'any'
         AND r.source_chart_object_id IS NULL AND r.target_chart_object_id IS NULL
         AND r.source_astral_point_id IS NULL AND r.target_astral_point_id IS NULL
         AND r.source_angle_point_id IS NULL AND r.target_angle_point_id IS NULL
        WHERE p.reference_version_id = (SELECT id FROM astral_reference_versions
            WHERE version = 'calculation_2026_v1')
        GROUP BY p.id, a.aspect_id, c.context HAVING count(*) = 1
    ) complete";
    assert_eq!(db.sql(contexts), "20");
}

fn assert_publication_guards(db: &Database) {
    db.rejects(
        "UPDATE astral_aspect_orb_rules SET orb_deg = orb_deg + 1
        WHERE reference_version_id = 2 AND id = (
            SELECT min(id) FROM astral_aspect_orb_rules WHERE reference_version_id = 2)",
    );
    db.rejects(
        "UPDATE astral_calculation_profiles SET phase_exact_deg = 0.2
        WHERE reference_version_id = 2",
    );
    db.rejects(
        "DELETE FROM astral_calculation_profile_aspects WHERE profile_id = (
        SELECT min(id) FROM astral_calculation_profiles WHERE reference_version_id = 2)",
    );

    db.sql(
        "INSERT INTO astral_reference_versions
        (id, version, status, description, is_locked, created_at)
        VALUES (900001, 'test_draft', 'draft', 'Publication test', false, now())",
    );
    let tables = [
        "astral_object_sign_dignities",
        "astral_aspect_definitions",
        "astral_aspect_orb_rules",
        "astral_essential_dignity_rules",
        "astral_accidental_dignity_rules",
        "astral_calculation_profiles",
    ];
    for table in tables {
        db.sql(&format!(
            "INSERT INTO {table}
             SELECT (jsonb_populate_record(NULL::{table}, to_jsonb(t) ||
                 jsonb_build_object('id', (to_jsonb(t)->>'id')::integer + 900000,
                                    'reference_version_id', 900001))).*
             FROM {table} t WHERE reference_version_id = 2"
        ));
    }
    db.sql(
        "INSERT INTO astral_calculation_profile_aspects (profile_id, aspect_id, intensity_thresholds)
        SELECT pa.profile_id + 900000, pa.aspect_id, pa.intensity_thresholds
        FROM astral_calculation_profile_aspects pa
        JOIN astral_calculation_profiles p ON p.id = pa.profile_id
        WHERE p.reference_version_id = 2",
    );
    assert_eq!(
        db.sql("SELECT astral_calculation_publication_valid(900001)"),
        "t"
    );
    assert_eq!(db.sql("SELECT astral_calculation_catalog_ready()"), "t");

    db.sql(
        "DELETE FROM astral_calculation_profile_aspects WHERE profile_id = (
        SELECT min(id) FROM astral_calculation_profiles WHERE reference_version_id = 900001)
        AND aspect_id = (SELECT min(id) FROM astral_aspects)",
    );
    assert_eq!(
        db.sql("SELECT astral_calculation_publication_valid(900001)"),
        "f"
    );
    db.rejects(
        "UPDATE astral_reference_versions SET status = 'published', is_locked = true
        WHERE id = 900001",
    );
    db.sql(
        "INSERT INTO astral_calculation_profile_aspects (profile_id, aspect_id, intensity_thresholds)
        SELECT pa.profile_id + 900000, pa.aspect_id, pa.intensity_thresholds
        FROM astral_calculation_profile_aspects pa
        JOIN astral_calculation_profiles p ON p.id = pa.profile_id
        WHERE p.reference_version_id = 2 AND pa.aspect_id = (SELECT min(id) FROM astral_aspects)
          AND p.id = (SELECT min(id) FROM astral_calculation_profiles WHERE reference_version_id = 2)",
    );

    // A reversed natal rule has the same rank for the same unordered pair.
    db.sql(
        "INSERT INTO astral_aspect_orb_rules
        SELECT (jsonb_populate_record(NULL::astral_aspect_orb_rules, to_jsonb(r) ||
            jsonb_build_object('id', 990001, 'source_body_type', r.target_body_type,
                'target_body_type', r.source_body_type, 'orb_deg', r.orb_deg + 0.5))).*
        FROM astral_aspect_orb_rules r
        WHERE r.reference_version_id = 900001 AND r.calculation_context = 'natal'
          AND r.source_body_type = 'luminary' AND r.target_body_type = 'any'
          AND r.is_enabled ORDER BY r.id LIMIT 1",
    );
    assert_eq!(
        db.sql("SELECT astral_calculation_publication_valid(900001)"),
        "f"
    );
    db.rejects(
        "UPDATE astral_reference_versions SET status = 'published', is_locked = true
        WHERE id = 900001",
    );
    assert_eq!(db.sql("SELECT astral_calculation_catalog_ready()"), "t");
    db.sql("DELETE FROM astral_aspect_orb_rules WHERE id = 990001");
    assert_eq!(
        db.sql("SELECT astral_calculation_publication_valid(900001)"),
        "t"
    );
    assert_invalid_draft_changes(db);
    calculation_profile_fixture::assert_invalid_typed_drafts(db);
    calculation_profile_fixture::assert_divergent_profiles(db);
}

fn assert_invalid_draft_changes(db: &Database) {
    let changes = [
        "UPDATE astral_calculation_profiles
         SET body_types = jsonb_set(body_types, '{1}', '\"angle\"'::jsonb)
         WHERE reference_version_id = 900001 AND code = 'traditional'",
        "UPDATE astral_object_sign_dignities SET chart_object_id = 11
         WHERE reference_version_id = 900001 AND astral_system_id = 1
           AND astral_sign_id = 1 AND astral_dignity_type_id = 1 AND is_primary",
        "DELETE FROM astral_accidental_dignity_rules WHERE id = (
            SELECT min(id) FROM astral_accidental_dignity_rules WHERE reference_version_id = 900001)",
    ];
    for change in changes {
        let query = format!(
            "BEGIN; {change}; SELECT astral_calculation_publication_valid(900001); ROLLBACK;"
        );
        assert_eq!(db.sql(&query), "f", "Unexpected valid draft after {change}");
        assert_eq!(
            db.sql("SELECT astral_calculation_publication_valid(900001)"),
            "t",
            "Draft was not restored after {change}"
        );
    }
}

#[test]
fn bootstrap_and_upgrade_are_atomic_and_repeatable() {
    let container = isolated_container();
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let revision =
        success(run(python().args([
            "scripts/import_json_db_to_postgres.py",
            "--print-revision",
        ])));
    let first = Database::create(&container, "first", nonce);
    let second = Database::create(&container, "second", nonce);
    let partial = Database::create(&container, "partial", nonce);
    let rollback = Database::create(&container, "rollback", nonce);

    for db in [&first, &second] {
        success(db.migrate(&revision, &[]));
        success(db.migrate(&revision, &["--verify-only"]));
        success(db.migrate(&revision, &[]));
        assert_eq!(
            db.sql("SELECT count(*) FROM llm_interpretation_profiles WHERE is_active"),
            "5"
        );
    }
    let counts = "SELECT count(*) FROM pg_tables WHERE schemaname = 'public'";
    assert_eq!(first.sql(counts), second.sql(counts));
    assert!(profile_snapshot(&first) == profile_snapshot(&second));
    assert_catalog(&first);
    assert_catalog(&second);
    calculation_phase_migration_fixture::verify(&container, nonce, &first);
    calculation_replay_migration_fixture::verify(&container, nonce, &first, &revision);
    calculation_windows_migration_fixture::verify(&container, nonce, &first, &revision);

    partial
        .sql("CREATE TABLE preserved (id integer PRIMARY KEY); INSERT INTO preserved VALUES (7)");
    assert!(!partial.migrate(&revision, &[]).status.success());
    assert_eq!(partial.sql("SELECT id FROM preserved"), "7");

    let failure = run(python().args([
        "-B", "-c",
        "import sys; sys.path.insert(0,'scripts'); import import_json_db_to_postgres as m; s=m.installation_sql(None,sys.argv[3]); m.target_psql(sys.argv[1],sys.argv[2],'postgres',s.replace('COMMIT;', 'SELECT 1/0; COMMIT;'))",
        &container, &rollback.name, &revision,
    ]));
    assert!(!failure.status.success());
    assert_eq!(
        rollback.sql("SELECT count(*) FROM pg_tables WHERE schemaname = 'public'"),
        "0"
    );

    let missing_profile = run(python().args([
        "-B", "-c",
        "import sys; sys.path.insert(0,'scripts'); import import_json_db_to_postgres as m; m.profile_sql(m.Path('missing_profile_directory'))",
    ]));
    assert!(!missing_profile.status.success());

    verify_historical_upgrades(&container, nonce, &revision, &first);
    calculation_job_scope_migration_fixture::verify(&container, nonce, &revision);
    calculation_job_lease_migration_fixture::verify(&container, nonce, &revision);
    calculation_admission_migration_fixture::verify(&container, nonce);

    assert_publication_guards(&second);

    first.sql("UPDATE llm_interpretation_profiles SET is_active = false WHERE profile_code = 'natal_light'");
    assert!(!first
        .migrate(&revision, &["--verify-only"])
        .status
        .success());
    assert!(!first.migrate(&revision, &[]).status.success());
}

fn verify_historical_upgrades(container: &str, nonce: u128, revision: &str, first: &Database) {
    let historical = Database::create(container, "historical", nonce);
    historical.historical("002");
    assert_eq!(
        historical.sql("SELECT revision FROM astral_calculation_schema_revisions"),
        "002"
    );
    historical.sql("CREATE TABLE preserved_history (id integer PRIMARY KEY); INSERT INTO preserved_history VALUES (42)");
    let before = legacy_snapshot(&historical);
    assert!(!historical.migrate(revision, &[]).status.success());
    success(historical.migrate(revision, &["--admission-closed"]));
    assert!(before == legacy_snapshot(&historical));
    assert!(profile_snapshot(first) == profile_snapshot(&historical));
    assert_catalog(&historical);
    let labels = "SELECT string_agg(label_family || '|' || label_code || '|' || label_template_en, ',' ORDER BY label_family, label_code) FROM astral_projection_label_definitions";
    assert_eq!(first.sql(labels), historical.sql(labels));
    assert_eq!(historical.sql("SELECT id FROM preserved_history"), "42");
    success(historical.migrate(revision, &[]));
    success(historical.migrate(revision, &["--verify-only"]));

    let adopted = Database::create(container, "adopted", nonce);
    adopted.historical("001");
    let before = legacy_snapshot(&adopted);
    adopted.sql("DROP TABLE astral_calculation_schema_revisions");
    assert!(!adopted
        .migrate(revision, &["--from-revision", "001"])
        .status
        .success());
    success(adopted.migrate(revision, &["--from-revision", "001", "--admission-closed"]));
    assert!(before == legacy_snapshot(&adopted));
    assert!(profile_snapshot(first) == profile_snapshot(&adopted));
    success(adopted.migrate(revision, &["--verify-only"]));
}
