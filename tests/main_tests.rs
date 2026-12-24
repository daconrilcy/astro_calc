use chrono::{TimeZone, Utc};

use astral_calculator::bootstrap::cli::{
    cli_options_from_args, output_contract_from_env, output_mode_from_args, root_output_dir,
    timestamped_output_filename, OutputContract, OutputMode,
};
use std::path::Path;

#[test]
fn output_mode_defaults_to_stdout() {
    assert_eq!(
        output_mode_from_args(Vec::<String>::new(), OutputMode::Stdout).unwrap(),
        OutputMode::Stdout
    );
}

#[test]
fn output_mode_accepts_file_flag() {
    assert_eq!(
        output_mode_from_args(["--file".to_string()], OutputMode::Stdout).unwrap(),
        OutputMode::File
    );
}

#[test]
fn output_mode_can_default_to_file_from_env() {
    assert_eq!(
        output_mode_from_args(Vec::<String>::new(), OutputMode::File).unwrap(),
        OutputMode::File
    );
}

#[test]
fn timestamped_output_filename_is_json_and_filesystem_safe() {
    let datetime = Utc.with_ymd_and_hms(2026, 6, 2, 12, 34, 56).unwrap();

    assert_eq!(
        timestamped_output_filename(datetime, OutputContract::AuditOnly),
        "basic_payload_20260602_123456.json"
    );
    assert_eq!(
        timestamped_output_filename(datetime, OutputContract::Engine),
        "astro_engine_response_20260602_123456.json"
    );
}

#[test]
fn cli_defaults_to_engine_contract() {
    assert_eq!(output_contract_from_env(), OutputContract::Engine);
}

#[test]
fn cli_accepts_audit_only_flag() {
    let options = cli_options_from_args(["--audit-only".to_string()], OutputMode::Stdout).unwrap();
    assert_eq!(options.output_contract, OutputContract::AuditOnly);
}

#[test]
fn cli_rejects_conflicting_contract_flags() {
    let result = cli_options_from_args(
        ["--engine".to_string(), "--audit-only".to_string()],
        OutputMode::Stdout,
    );
    assert!(result.is_err());
    let error = result.err().unwrap().to_string();
    assert!(error.contains("cannot use --engine and --audit-only"));
}

#[test]
fn root_output_dir_is_parent_of_crate_output_dir() {
    assert_eq!(
        root_output_dir(),
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("crate should have parent")
            .join("output")
    );
}

#[test]
fn cli_facts_is_exclusive() {
    let options = cli_options_from_args(["--facts".to_string()], OutputMode::Stdout).unwrap();
    assert_eq!(options.output_contract, OutputContract::Facts);
    for other in ["--engine", "--audit-only"] {
        assert!(cli_options_from_args(
            ["--facts".to_string(), other.to_string()],
            OutputMode::Stdout
        )
        .is_err());
    }
}

fn cli_command() -> std::process::Command {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_astral_calculator"));
    for key in [
        "ASTRAL_REFERENCE_VERSION_ID",
        "ASTRAL_CALCULATION_PROFILE_ID",
        "ASTRAL_CALCULATION_TYPE",
        "ASTRAL_OUTPUT_CONTRACT",
        "ASTRAL_OUTPUT_FILE",
        "ASTRAL_OUTPUT_MODE",
        "ASTRAL_WINDOW_START",
        "ASTRAL_WINDOW_END",
        "ASTRAL_UTC_OFFSET_SECONDS",
        "ASTRAL_WINDOW_RESUME",
        "ASTRAL_WINDOW_RESUME_SECRET",
        "ASTRAL_CLIENT_ID",
        "ASTRAL_IDEMPOTENCY_KEY",
        "ASTRAL_ZODIACAL_REFERENCE_SYSTEM_ID",
        "ASTRAL_COORDINATE_REFERENCE_SYSTEM_ID",
        "ASTRAL_HOUSE_SYSTEM_ID",
        "ASTRAL_ZODIACAL_REFERENCE_SYSTEM",
        "ASTRAL_COORDINATE_REFERENCE_SYSTEM",
    ] {
        command.env(key, "");
    }
    command
        .env("ASTRAL_ASTROLOGY_PROFILE", "traditional")
        .env("ASTRAL_TIME_PRECISION", "exact")
        .env("ASTRAL_BIRTH_DATE", "2000-01-01")
        .env("ASTRAL_BIRTH_TIME", "12:00:00")
        .env("ASTRAL_BIRTH_TIMEZONE", "UTC")
        .env("ASTRAL_LATITUDE_DEG", "48.8566")
        .env("ASTRAL_LONGITUDE_DEG", "2.3522")
        .env("ASTRAL_HOUSE_SYSTEM", "placidus")
        .env("ASTRAL_PROJECTION_LEVEL", "compact")
        .env("ASTRAL_OUTPUT_LANGUAGE", "fr");
    command
}

#[test]
fn help_and_invalid_arguments_do_not_require_database() {
    let output = cli_command()
        .arg("--help")
        .env("DATABASE_URL", "invalid-secret")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("--facts"));
    assert!(output.stderr.is_empty());
    let output = cli_command()
        .arg("secret-invalid-argument")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(!String::from_utf8_lossy(&output.stderr).contains("secret-invalid-argument"));
}

#[test]
fn cli_rejects_missing_profile_synastry_and_legacy_without_leaking_inputs() {
    for (argument, key, value, code) in [
        (
            "--facts",
            "ASTRAL_ASTROLOGY_PROFILE",
            "",
            "INVALID_PROFILE_SELECTION",
        ),
        (
            "--engine",
            "ASTRAL_CALCULATION_TYPE",
            "synastry",
            "CALCULATION_TYPE_UNSUPPORTED",
        ),
        (
            "--audit-only",
            "ASTRAL_CLIENT_ID",
            "secret-value",
            "UNSUPPORTED_CONTRACT",
        ),
    ] {
        let output = cli_command()
            .arg(argument)
            .env(key, value)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(code), "{stderr}");
        assert!(!stderr.contains("secret-value"));
    }
}

#[cfg(not(feature = "swisseph-engine"))]
#[test]
fn cli_without_swiss_refuses_calculation() {
    let output = cli_command().arg("--facts").output().unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("EPHEMERIS_UNAVAILABLE"));
}

#[cfg(feature = "swisseph-engine")]
fn candidate_output(command: &mut std::process::Command) -> serde_json::Value {
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    serde_json::from_slice(&output.stdout).unwrap()
}

#[cfg(feature = "swisseph-engine")]
fn assert_test_database() {
    let expected = std::env::var("ASTRAL_CALCULATION_TEST_DATABASE")
        .expect("Set ASTRAL_CALCULATION_TEST_DATABASE to the isolated test database.");
    assert!(expected.starts_with('p') && expected.contains('_'));
    let url =
        std::env::var("DATABASE_URL").expect("Set DATABASE_URL for the isolated test database.");
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let pool = sqlx::PgPool::connect(&url)
            .await
            .expect("Test database unavailable.");
        let identity: (String, String) =
            sqlx::query_as("SELECT current_database(), current_schema()")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(identity, (expected, "public".into()));
        pool.close().await;
    });
}

#[cfg(feature = "swisseph-engine")]
#[test]
fn cli_both_schools_return_the_same_facts_in_both_modes() {
    assert_test_database();
    let mut schools = Vec::new();
    for school in ["traditional", "modern"] {
        let facts = candidate_output(
            cli_command()
                .env("ASTRAL_ASTROLOGY_PROFILE", school)
                .arg("--facts"),
        );
        let engine = candidate_output(
            cli_command()
                .env("ASTRAL_ASTROLOGY_PROFILE", school)
                .arg("--engine"),
        );
        assert_eq!(facts["contract_version"], "natal_facts_v1");
        assert_eq!(
            engine["response_contract_version"],
            "astro_engine_response_v2"
        );
        assert_eq!(engine["facts"], facts);
        assert_eq!(facts["positions"].as_array().unwrap().len(), 14);
        assert_eq!(facts["house_cusps"].as_array().unwrap().len(), 12);
        assert_eq!(facts["aspects"].as_array().unwrap().len(), 20);
        schools.push(facts);
    }
    assert_ne!(schools[0]["geometry"], schools[1]["geometry"]);
}

#[cfg(feature = "swisseph-engine")]
#[test]
fn cli_short_window_can_resume_with_original_credentials() {
    assert_test_database();
    for mode in ["--facts", "--engine"] {
        let key = format!("cli-window-{}-{mode}", std::process::id());
        let make = || {
            let mut command = cli_command();
            command
                .env("ASTRAL_TIME_PRECISION", "approximate")
                .env("ASTRAL_WINDOW_START", "2000-01-01T12:00:00")
                .env("ASTRAL_WINDOW_END", "2000-01-01T12:00:03")
                .env("ASTRAL_UTC_OFFSET_SECONDS", "0")
                .env("ASTRAL_CLIENT_ID", "cli-test-client")
                .env("ASTRAL_IDEMPOTENCY_KEY", &key)
                .env(
                    "ASTRAL_WINDOW_RESUME_SECRET",
                    "0123456789abcdef0123456789abcdef",
                )
                .arg(mode);
            command
        };
        let initial = candidate_output(&mut make());
        assert_eq!(initial["status"], "complete");
        assert_eq!(initial["result"]["resolution_seconds"], 1);
        let resumed = candidate_output(make().env("ASTRAL_WINDOW_RESUME", "true"));
        assert_eq!(initial, resumed);
        let denied = make()
            .env("ASTRAL_WINDOW_RESUME", "true")
            .env(
                "ASTRAL_WINDOW_RESUME_SECRET",
                "abcdef0123456789abcdef0123456789",
            )
            .output()
            .unwrap();
        assert!(!denied.status.success());
        assert!(denied.stdout.is_empty());
        assert!(
            !String::from_utf8_lossy(&denied.stderr).contains("abcdef0123456789abcdef0123456789")
        );
    }
}

#[cfg(feature = "swisseph-engine")]
#[test]
fn cli_rejects_invalid_projection_and_polar_geometry() {
    assert_test_database();
    for (key, value, code) in [
        (
            "ASTRAL_PROJECTION_LEVEL",
            "invalid-secret",
            "INVALID_REQUEST_STRUCTURE",
        ),
        ("ASTRAL_LATITUDE_DEG", "80", "INVALID_HOUSE_GEOMETRY"),
    ] {
        let output = cli_command()
            .arg("--engine")
            .env(key, value)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(code), "{stderr}");
        assert!(!stderr.contains("invalid-secret"));
    }
}

#[cfg(feature = "swisseph-engine")]
#[test]
fn cli_rejects_contradictory_reference_selections() {
    assert_test_database();
    for (key, value, code) in [
        (
            "ASTRAL_REFERENCE_VERSION_ID",
            "-1",
            "INVALID_PROFILE_SELECTION",
        ),
        (
            "ASTRAL_CALCULATION_PROFILE_ID",
            "1",
            "INVALID_PROFILE_SELECTION",
        ),
        (
            "ASTRAL_HOUSE_SYSTEM_ID",
            "-1",
            "UNSUPPORTED_REFERENCE_SYSTEM",
        ),
    ] {
        let output = cli_command()
            .arg("--facts")
            .env(key, value)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(code), "{stderr}");
    }
}
