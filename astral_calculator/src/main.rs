//! Command-line adapter for the candidate natal calculation contracts.

#[cfg(feature = "swisseph-engine")]
use astral_calculator::application::ports::WindowAccess;
#[cfg(feature = "swisseph-engine")]
use astral_calculator::application::window_calculation::{
    hash_window_credential, WindowPolicy, WindowProduct, WindowResponse,
};
use astral_calculator::application::window_calculation::{WindowError, WindowInvalidCause};
#[cfg(feature = "swisseph-engine")]
use astral_calculator::astrology::ephemeris::SwissEphemerisEngine;
use astral_calculator::bootstrap::cli::{
    cli_options_from_args, output_mode_from_env, OutputContract, CLI_HELP,
};
#[cfg(feature = "swisseph-engine")]
use astral_calculator::bootstrap::cli::{
    root_output_dir, write_timestamped_output_file, OutputMode,
};
#[cfg(feature = "swisseph-engine")]
use astral_calculator::bootstrap::db::connect_from_env;
use astral_calculator::bootstrap::env::load_dotenv;
#[cfg(feature = "swisseph-engine")]
use astral_calculator::bootstrap::env::{ephemeris_path_from_env, runtime_options_from_env};
#[cfg(feature = "swisseph-engine")]
use astral_calculator::domain::{CandidateBirth, CandidateRequest, CivilPrecision};
use astral_calculator::engine::env::candidate_profile_from_env;
#[cfg(feature = "swisseph-engine")]
use astral_calculator::engine::env::candidate_request_from_env;
#[cfg(feature = "swisseph-engine")]
use astral_calculator::features::natal::application::natal_calculation_service::CandidateProjectionOptions;
#[cfg(feature = "swisseph-engine")]
use astral_calculator::infra::db::reference_repository::ReferenceRepository;
use astral_calculator::runtime::RuntimeError;
#[cfg(feature = "swisseph-engine")]
use astral_calculator::runtime::{build_runtime_service, build_window_service};
#[cfg(feature = "swisseph-engine")]
use serde::Serialize;
#[cfg(feature = "swisseph-engine")]
use serde_json::{json, Value};

struct Failure {
    code: &'static str,
    field: &'static str,
    action: &'static str,
}

impl Failure {
    fn new(code: &'static str, field: &'static str, action: &'static str) -> Self {
        Self {
            code,
            field,
            action,
        }
    }
}

impl From<RuntimeError> for Failure {
    fn from(error: RuntimeError) -> Self {
        let (code, field, action) = error.diagnostic();
        Self::new(code, field, action)
    }
}

impl From<WindowError> for Failure {
    fn from(error: WindowError) -> Self {
        let (code, field) = match error {
            WindowError::Unauthorized => ("UNAUTHORIZED", "credentials"),
            WindowError::Forbidden => ("WINDOW_FORBIDDEN", "credentials"),
            WindowError::Conflict => ("WINDOW_CONFLICT", "idempotency-key"),
            WindowError::VersionChanged => ("WINDOW_VERSION_CHANGED", "selection"),
            WindowError::Expired => ("WINDOW_EXPIRED", "idempotency-key"),
            WindowError::NotFound => ("WINDOW_NOT_FOUND", "idempotency-key"),
            WindowError::Quota => ("WINDOW_QUOTA", "credentials"),
            WindowError::GlobalQuota => ("WINDOW_SATURATED", "request"),
            WindowError::Unavailable => ("WINDOW_DEPENDENCY_UNAVAILABLE", "request"),
            WindowError::Timeout => ("WINDOW_TIMEOUT", "request"),
            WindowError::Closed => ("WINDOW_STOPPED", "request"),
            WindowError::SourceUnavailable => ("WINDOW_SOURCE_UNAVAILABLE", "date"),
            WindowError::ReferencesUnavailable => ("WINDOW_REFERENCES_UNAVAILABLE", "selection"),
            WindowError::TaskUnavailable => ("WINDOW_TASK_UNAVAILABLE", "request"),
            WindowError::Internal(_) => ("WINDOW_INTERNAL", "request"),
            WindowError::Invalid(cause) => match cause {
                WindowInvalidCause::Selection => ("WINDOW_INVALID_SELECTION", "selection"),
                WindowInvalidCause::Timezone => ("WINDOW_INVALID_TIMEZONE", "timezone"),
                WindowInvalidCause::Interval => ("WINDOW_INVALID_INTERVAL", "precision"),
                WindowInvalidCause::System => ("WINDOW_INVALID_SYSTEM", "systems"),
                WindowInvalidCause::Location => ("WINDOW_INVALID_LOCATION", "location"),
                WindowInvalidCause::Geometry => ("WINDOW_INVALID_GEOMETRY", "location"),
                WindowInvalidCause::Coverage => ("WINDOW_OUTSIDE_COVERAGE", "date"),
            },
        };
        Self::new(
            code,
            field,
            "Check the request or retry with the required credentials.",
        )
    }
}

#[cfg(feature = "swisseph-engine")]
#[derive(Serialize)]
struct Versioned<T> {
    response_contract_version: &'static str,
    #[serde(flatten)]
    response: T,
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() == 1 && matches!(args[0].as_str(), "--help" | "-h") {
        println!("{CLI_HELP}");
        return;
    }
    load_dotenv();
    match run(args).await {
        Ok(()) => {}
        Err(error) => {
            eprintln!(
                "{} field={} action={}",
                error.code, error.field, error.action
            );
            std::process::exit(1);
        }
    }
}

async fn run(args: Vec<String>) -> Result<(), Failure> {
    let cli = cli_options_from_args(args, output_mode_from_env())
        .map_err(|_| Failure::new("INVALID_CLI_ARGUMENT", "arguments", "Use --help."))?;
    if cli.output_contract == OutputContract::AuditOnly {
        return Err(Failure::new(
            "UNSUPPORTED_CONTRACT",
            "output",
            "Select --engine or --facts.",
        ));
    }
    if std::env::var("ASTRAL_CALCULATION_TYPE")
        .is_ok_and(|value| !value.trim().is_empty() && value != "natal")
    {
        return Err(Failure::new(
            "CALCULATION_TYPE_UNSUPPORTED",
            "calculation_type",
            "Select natal.",
        ));
    }
    let profile = candidate_profile_from_env().map_err(input_failure)?;
    #[cfg(not(feature = "swisseph-engine"))]
    {
        let _ = profile;
        Err(Failure::new(
            "EPHEMERIS_UNAVAILABLE",
            "date",
            "Build with the swisseph-engine feature.",
        ))
    }
    #[cfg(feature = "swisseph-engine")]
    {
        validate_projection(cli.output_contract)?;
        if std::env::var_os("DATABASE_URL").is_none()
            && ["POSTGRES_USER", "POSTGRES_PASSWORD", "POSTGRES_DB"]
                .iter()
                .any(|key| std::env::var_os(key).is_none())
        {
            return Err(Failure::new(
                "DEPENDENCY_UNAVAILABLE",
                "database",
                "Configure the database connection.",
            ));
        }
        let pool = connect_from_env().await.map_err(|_| {
            Failure::new(
                "DEPENDENCY_UNAVAILABLE",
                "database",
                "Check the database connection.",
            )
        })?;
        let references = ReferenceRepository::new(pool.clone());
        let version = references
            .published_calculation_version(profile.code())
            .await?;
        let request = candidate_request_from_env(&references, profile, version)
            .await
            .map_err(input_failure)?;
        let value = calculate(pool, request, cli.output_contract).await?;
        let json = serde_json::to_string_pretty(&value).map_err(|_| internal_failure())?;
        match cli.output_mode {
            OutputMode::Stdout => println!("{json}"),
            OutputMode::File => {
                write_timestamped_output_file(root_output_dir(), &json, cli.output_contract)
                    .map_err(|_| {
                        Failure::new(
                            "OUTPUT_UNAVAILABLE",
                            "output",
                            "Check the output directory.",
                        )
                    })?;
            }
        }
        Ok(())
    }
}

fn input_failure(code: &'static str) -> Failure {
    let field = match code {
        "INVALID_PROFILE_SELECTION" => "selection",
        "INVALID_LOCATION" => "location",
        "UNSUPPORTED_REFERENCE_SYSTEM" => "systems",
        "INVALID_CIVIL_INTERVAL" => "precision",
        "DEPENDENCY_UNAVAILABLE" | "REFERENCE_DATA_UNAVAILABLE" => "selection",
        _ => "precision",
    };
    Failure::new(
        code,
        field,
        "Check the corresponding ASTRAL environment settings.",
    )
}

#[cfg(feature = "swisseph-engine")]
fn internal_failure() -> Failure {
    Failure::new("INTERNAL_ERROR", "request", "Calculation invariant failed.")
}

#[cfg(feature = "swisseph-engine")]
fn validate_projection(contract: OutputContract) -> Result<(), Failure> {
    if contract == OutputContract::Engine
        && setting("ASTRAL_PROJECTION_LEVEL").is_some_and(|level| {
            !matches!(level.as_str(), "compact" | "standard" | "rich" | "expert")
        })
    {
        return Err(Failure::new(
            "INVALID_REQUEST_STRUCTURE",
            "projection_level",
            "Select a supported projection level.",
        ));
    }
    Ok(())
}

#[cfg(feature = "swisseph-engine")]
async fn calculate(
    pool: sqlx::PgPool,
    request: CandidateRequest<CandidateBirth>,
    contract: OutputContract,
) -> Result<Value, Failure> {
    let options = runtime_options_from_env();
    if !matches!(request.input.precision, CivilPrecision::Exact { .. }) {
        let service = build_window_service(
            pool,
            SwissEphemerisEngine::new(ephemeris_path_from_env()),
            options,
            WindowPolicy::default(),
        );
        let access = window_access()?;
        let binding = window_binding(contract)?;
        let mut resume = resume_from_env()?;
        loop {
            let response = service
                .calculate_bound(
                    request.clone(),
                    access.clone(),
                    resume,
                    WindowProduct::Natal,
                    Some(&binding),
                )
                .await?;
            match response {
                WindowResponse::Progress { .. } => resume = true,
                WindowResponse::Complete { result } => {
                    return Ok(json!({
                        "response_contract_version": "astro_engine_response_v2",
                        "status": "complete", "result": result
                    }));
                }
            }
        }
    }
    let projection = CandidateProjectionOptions {
        client_scope: client_scope(),
        product_code: "basic".into(),
        language_code: setting("ASTRAL_OUTPUT_LANGUAGE").unwrap_or_else(|| "fr".into()),
        client_idempotency_key: setting("ASTRAL_IDEMPOTENCY_KEY"),
    };
    let service = build_runtime_service(
        pool,
        SwissEphemerisEngine::new(ephemeris_path_from_env()),
        options,
    );
    match contract {
        OutputContract::Facts => {
            let facts = service
                .calculate_natal_candidate_facts(request, projection)
                .await?;
            serde_json::to_value(facts).map_err(|_| internal_failure())
        }
        OutputContract::Engine => {
            let level = setting("ASTRAL_PROJECTION_LEVEL").unwrap_or_else(|| "standard".into());
            let label = setting("ASTRAL_LOCATION_LABEL");
            let response = service
                .calculate_natal_candidate(request, projection, &level, label.as_deref())
                .await?;
            serde_json::to_value(Versioned {
                response_contract_version: "astro_engine_response_v2",
                response,
            })
            .map_err(|_| internal_failure())
        }
        OutputContract::AuditOnly => Err(internal_failure()),
    }
}

#[cfg(feature = "swisseph-engine")]
fn setting(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

#[cfg(feature = "swisseph-engine")]
fn client_scope() -> String {
    let client = setting("ASTRAL_CLIENT_ID").unwrap_or_else(|| "local".into());
    hash_window_credential("cli-client", &client)
}

#[cfg(feature = "swisseph-engine")]
fn window_access() -> Result<WindowAccess, Failure> {
    let invalid = || {
        Failure::new(
            "UNAUTHORIZED",
            "credentials",
            "Set the original client ID, key and resume secret.",
        )
    };
    let client = setting("ASTRAL_CLIENT_ID").ok_or_else(invalid)?;
    let key = setting("ASTRAL_IDEMPOTENCY_KEY")
        .filter(|key| key.len() <= 128 && key.bytes().all(|c| c.is_ascii_graphic()))
        .ok_or_else(invalid)?;
    let secret = setting("ASTRAL_WINDOW_RESUME_SECRET")
        .filter(|secret| {
            (32..=128).contains(&secret.len())
                && secret.len() % 2 == 0
                && secret.bytes().all(|c| c.is_ascii_hexdigit())
        })
        .ok_or_else(invalid)?;
    Ok(WindowAccess {
        scope_hash: hash_window_credential("cli-client", &client),
        key_hash: hash_window_credential("idempotency-key", &key),
        secret_hash: Some(hash_window_credential("resume-secret", &secret)),
    })
}

#[cfg(feature = "swisseph-engine")]
fn resume_from_env() -> Result<bool, Failure> {
    match setting("ASTRAL_WINDOW_RESUME").as_deref() {
        None | Some("false") => Ok(false),
        Some("true") => Ok(true),
        _ => Err(input_failure("INVALID_CLI_ARGUMENT")),
    }
}

#[cfg(feature = "swisseph-engine")]
fn window_binding(contract: OutputContract) -> Result<String, Failure> {
    let product = match contract {
        OutputContract::Engine => "natal",
        OutputContract::Facts => "facts",
        OutputContract::AuditOnly => return Err(internal_failure()),
    };
    Ok(hash_window_credential("candidate-envelope-v2", &json!({
        "version": "astro_engine_request_v2",
        "type": "natal",
        "product": product,
        "projection_level": if product == "facts" { "standard".into() } else {
            setting("ASTRAL_PROJECTION_LEVEL").unwrap_or_else(|| "standard".into())
        },
        "language_code": setting("ASTRAL_OUTPUT_LANGUAGE").unwrap_or_else(|| "fr".into()),
        "location_label": if product == "facts" { None } else { setting("ASTRAL_LOCATION_LABEL") },
    }).to_string()))
}
