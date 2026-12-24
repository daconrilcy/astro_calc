//! Module astral_calculator\src\bootstrap\cli.rs du moteur astral_calculator.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Enum OutputMode.
pub enum OutputMode {
    Stdout,
    File,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Enum OutputContract.
pub enum OutputContract {
    /// Enveloppe `astro_engine_response_v1` (defaut 4A).
    Engine,
    /// Faits indépendants de la projection éditoriale.
    Facts,
    /// Payload audit brut `natal_structured_v14` (scripts golden v13).
    AuditOnly,
}

/// Structure CliOptions.
pub struct CliOptions {
    pub output_mode: OutputMode,
    pub output_contract: OutputContract,
}

/// Fonction cli_options_from_args.
pub fn cli_options_from_args(
    args: impl IntoIterator<Item = String>,
    default_mode: OutputMode,
) -> Result<CliOptions, Box<dyn std::error::Error>> {
    let mut output_mode = default_mode;
    let mut output_contract = output_contract_from_env();
    let mut saw_engine = false;
    let mut saw_audit = false;
    let mut saw_facts = false;

    for arg in args {
        match arg.as_str() {
            "--file" => output_mode = OutputMode::File,
            "--audit-only" => {
                output_contract = OutputContract::AuditOnly;
                saw_audit = true;
            }
            "--engine" => {
                output_contract = OutputContract::Engine;
                saw_engine = true;
            }
            "--facts" => {
                output_contract = OutputContract::Facts;
                saw_facts = true;
            }
            "--help" | "-h" => {
                return Err(CLI_HELP.into());
            }
            _ => {
                return Err(
                    "unknown argument; usage: cargo run -- [--file] [--engine|--facts]".into(),
                );
            }
        }
    }

    if saw_facts && (saw_engine || saw_audit) {
        return Err("cannot combine --facts with another output contract".into());
    }
    if saw_engine && saw_audit {
        return Err(
            "cannot use --engine and --audit-only together; choose one output contract".into(),
        );
    }

    Ok(CliOptions {
        output_mode,
        output_contract,
    })
}

/// Aide affichée avant tout accès aux dépendances.
pub const CLI_HELP: &str = "Usage: astral_calculator [--engine|--facts] [--file]\n\
    ASTRAL_ASTROLOGY_PROFILE: traditional or modern\n\
    ASTRAL_TIME_PRECISION: exact, approximate or unknown\n\
    ASTRAL_BIRTH_DATE, ASTRAL_BIRTH_TIME, ASTRAL_BIRTH_TIMEZONE\n\
    ASTRAL_WINDOW_START, ASTRAL_WINDOW_END: optional civil interval for approximate time\n\
    ASTRAL_UTC_OFFSET_SECONDS: optional offset for ambiguous civil time\n\
    ASTRAL_CLIENT_ID, ASTRAL_IDEMPOTENCY_KEY, ASTRAL_WINDOW_RESUME_SECRET: window credentials\n\
    ASTRAL_WINDOW_RESUME=true: resume a previously submitted window";

/// Fonction output_mode_from_args.
pub fn output_mode_from_args(
    args: impl IntoIterator<Item = String>,
    default_mode: OutputMode,
) -> Result<OutputMode, Box<dyn std::error::Error>> {
    Ok(cli_options_from_args(args, default_mode)?.output_mode)
}

/// Fonction output_contract_from_env.
pub fn output_contract_from_env() -> OutputContract {
    match std::env::var("ASTRAL_OUTPUT_CONTRACT")
        .ok()
        .map(|value| value.to_ascii_lowercase())
        .as_deref()
    {
        Some("audit" | "audit_only" | "natal_structured_v14" | "v13") => OutputContract::AuditOnly,
        Some("facts") => OutputContract::Facts,
        Some("engine" | "astro_engine_response_v1" | "4a") => OutputContract::Engine,
        _ => OutputContract::Engine,
    }
}

/// Fonction output_mode_from_env.
pub fn output_mode_from_env() -> OutputMode {
    if env_flag_enabled("ASTRAL_OUTPUT_FILE")
        || std::env::var("ASTRAL_OUTPUT_MODE")
            .ok()
            .is_some_and(|value| value.eq_ignore_ascii_case("file"))
    {
        OutputMode::File
    } else {
        OutputMode::Stdout
    }
}

/// Fonction root_output_dir.
pub fn root_output_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")))
        .join("output")
}

/// Fonction timestamped_output_filename.
pub fn timestamped_output_filename(datetime: DateTime<Utc>, contract: OutputContract) -> String {
    let stem = match contract {
        OutputContract::Engine => "astro_engine_response",
        OutputContract::Facts => "natal_facts",
        OutputContract::AuditOnly => "basic_payload",
    };
    format!("{stem}_{}.json", datetime.format("%Y%m%d_%H%M%S"))
}

/// Fonction write_timestamped_output_file.
pub fn write_timestamped_output_file(
    output_dir: impl AsRef<Path>,
    json: &str,
    contract: OutputContract,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let output_dir = output_dir.as_ref();
    std::fs::create_dir_all(output_dir)?;

    let path = output_dir.join(timestamped_output_filename(Utc::now(), contract));
    std::fs::write(&path, json)?;
    Ok(path)
}

/// Fonction env_flag_enabled.
fn env_flag_enabled(name: &str) -> bool {
    std::env::var(name).ok().is_some_and(|value| {
        matches!(
            value.to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}
