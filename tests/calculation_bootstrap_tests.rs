use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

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
        success(
            Command::new("docker")
                .args(["exec", container, "createdb", "-U", "postgres", &name])
                .output()
                .unwrap(),
        );
        Self {
            container: container.to_owned(),
            name,
        }
    }

    fn sql(&self, sql: &str) -> String {
        success(run(Command::new("docker").args([
            "exec",
            &self.container,
            "psql",
            "-X",
            "-q",
            "-t",
            "-A",
            "-v",
            "ON_ERROR_STOP=1",
            "-U",
            "postgres",
            "-d",
            &self.name,
            "-c",
            sql,
        ])))
    }

    fn migrate(&self, revision: &str, options: &[&str]) -> Output {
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
}

impl Drop for Database {
    fn drop(&mut self) {
        let _ = Command::new("docker")
            .args([
                "exec",
                &self.container,
                "dropdb",
                "-U",
                "postgres",
                &self.name,
            ])
            .output();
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

    assert!(revision.as_str() >= "002");
    second.sql("CREATE TABLE preserved_history (id integer PRIMARY KEY); INSERT INTO preserved_history VALUES (42)");
    second.sql("DELETE FROM astral_projection_label_definitions WHERE label_family IN ('tonal_absence', 'intensity_modifier'); UPDATE astral_calculation_schema_revisions SET revision = '001'");
    assert!(!second.migrate(&revision, &[]).status.success());
    success(second.migrate(&revision, &["--admission-closed"]));
    let labels = "SELECT string_agg(label_family || '|' || label_code || '|' || label_template_en, ',' ORDER BY label_family, label_code) FROM astral_projection_label_definitions";
    assert_eq!(first.sql(labels), second.sql(labels));
    assert_eq!(second.sql("SELECT id FROM preserved_history"), "42");

    second.sql("DROP TABLE astral_calculation_schema_revisions");
    assert!(!second
        .migrate(&revision, &["--from-revision", "001"])
        .status
        .success());
    success(second.migrate(&revision, &["--from-revision", "001", "--admission-closed"]));
    success(second.migrate(&revision, &["--verify-only"]));

    first.sql("UPDATE llm_interpretation_profiles SET is_active = false WHERE profile_code = 'natal_light'");
    assert!(!first
        .migrate(&revision, &["--verify-only"])
        .status
        .success());
    assert!(!first.migrate(&revision, &[]).status.success());
}
