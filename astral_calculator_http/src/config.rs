//! Charge, normalise et valide la configuration du serveur HTTP.
//! Ce module lit les variables d'environnement, applique les valeurs par defaut
//! et bloque le demarrage si les chemins ou les conditions reseau sont incoherents.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use astral_calculator::bootstrap::env::load_dotenv;

/// Regroupe tous les parametres utilises par le service HTTP.
#[derive(Clone)]
pub struct AppConfig {
    pub bind_addr: SocketAddr,
    pub allow_public_bind: bool,
    pub api_key: Option<String>,
    pub max_body_bytes: usize,
    pub request_timeout_ms: u64,
    pub schemas_dir: PathBuf,
    pub openapi_path: PathBuf,
}

impl AppConfig {
    /// Construit la configuration a partir de l'environnement courant.
    /// Les variables invalides retombent sur des valeurs par defaut explicites.
    pub fn from_env() -> Self {
        load_dotenv();

        let host = env_var("ASTRAL_CALCULATOR_HOST").unwrap_or_else(|| "127.0.0.1".into());
        let port = parse_env_u16("ASTRAL_CALCULATOR_PORT", 8080);
        let schemas_dir = env_var("ASTRAL_CALCULATOR_SCHEMAS_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(default_schemas_dir);
        let openapi_path = env_var("ASTRAL_CALCULATOR_OPENAPI_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|| schemas_dir.join("openapi.yaml"));

        Self {
            bind_addr: format!("{host}:{port}")
                .parse()
                .expect("valid ASTRAL_CALCULATOR bind address"),
            allow_public_bind: env_bool("ASTRAL_CALCULATOR_ALLOW_PUBLIC_BIND", false),
            api_key: env_var("ASTRAL_CALCULATOR_API_KEY"),
            max_body_bytes: parse_env_usize("ASTRAL_CALCULATOR_MAX_BODY_BYTES", 262_144),
            request_timeout_ms: parse_env_u64("ASTRAL_CALCULATOR_REQUEST_TIMEOUT_MS", 900_000),
            schemas_dir,
            openapi_path,
        }
    }

    /// Indique si le serveur doit exiger une authentification par cle API.
    pub fn requires_auth(&self) -> bool {
        self.api_key
            .as_ref()
            .is_some_and(|key| !key.trim().is_empty())
    }

    /// Verifie que la configuration est exploitable avant le demarrage.
    /// Cette validation couvre le bind reseau, les schemas et le fichier OpenAPI.
    pub fn validate(&self) -> Result<(), String> {
        if self.bind_addr.ip().is_unspecified() && !self.allow_public_bind {
            return Err(format!(
                "binding to {} requires ASTRAL_CALCULATOR_ALLOW_PUBLIC_BIND=true",
                self.bind_addr
            ));
        }
        if !self.schemas_dir.is_dir() {
            return Err(format!(
                "schemas directory not found: {}",
                self.schemas_dir.display()
            ));
        }
        validate_path_within(&self.openapi_path, &self.schemas_dir)?;
        if !self.openapi_path.is_file() {
            return Err(format!(
                "OpenAPI file not found: {}",
                self.openapi_path.display()
            ));
        }
        Ok(())
    }
}

/// Retrouve le repertoire de schemas par defaut dans le depot.
fn default_schemas_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        let candidate = PathBuf::from(dir)
            .join("..")
            .join("contracts")
            .join("calculator");
        if candidate.is_dir() {
            return candidate;
        }
    }
    PathBuf::from("contracts/calculator")
}

/// Verifie qu'un chemin reste dans le repertoire autorise apres resolution.
pub fn validate_path_within(path: &Path, allowed_dir: &Path) -> Result<(), String> {
    let allowed = allowed_dir
        .canonicalize()
        .map_err(|e| format!("invalid schemas dir {}: {e}", allowed_dir.display()))?;
    let resolved = if path.exists() {
        path.canonicalize()
    } else {
        path.parent()
            .unwrap_or(path)
            .canonicalize()
            .map(|parent| parent.join(path.file_name().unwrap_or_default()))
    }
    .map_err(|e| format!("invalid path {}: {e}", path.display()))?;

    if !resolved.starts_with(&allowed) {
        return Err(format!(
            "path {} escapes allowed directory {}",
            path.display(),
            allowed.display()
        ));
    }
    Ok(())
}

/// Lit un entier `u16` depuis l'environnement avec repli sur une valeur par defaut.
fn parse_env_u16(name: &str, default: u16) -> u16 {
    env_var(name)
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| {
            if std::env::var(name).is_ok() {
                tracing::warn!(name, "invalid u16 env value; using default");
            }
            default
        })
}

/// Lit un entier `u64` depuis l'environnement avec repli sur une valeur par defaut.
fn parse_env_u64(name: &str, default: u64) -> u64 {
    env_var(name)
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| {
            if std::env::var(name).is_ok() {
                tracing::warn!(name, "invalid u64 env value; using default");
            }
            default
        })
}

/// Lit un entier `usize` depuis l'environnement avec repli sur une valeur par defaut.
fn parse_env_usize(name: &str, default: usize) -> usize {
    env_var(name)
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| {
            if std::env::var(name).is_ok() {
                tracing::warn!(name, "invalid usize env value; using default");
            }
            default
        })
}

/// Recupere une variable d'environnement, en supprimant les blancs superflus.
fn env_var(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Recupere une variable booleenne avec des formes textuelles courantes.
fn env_bool(name: &str, default: bool) -> bool {
    env_var(name)
        .map(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
        .unwrap_or(default)
}

impl std::fmt::Debug for AppConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AppConfig")
            .field("bind_addr", &self.bind_addr)
            .field("allow_public_bind", &self.allow_public_bind)
            .field("auth_enabled", &self.requires_auth())
            .field("max_body_bytes", &self.max_body_bytes)
            .field("request_timeout_ms", &self.request_timeout_ms)
            .field("schemas_dir", &self.schemas_dir)
            .field("openapi_path", &self.openapi_path)
            .finish()
    }
}
impl AppConfig {
    /// Politique des fenêtres candidates. Les valeurs sont validées avant admission.
    pub fn window_policy(
        &self,
    ) -> Result<astral_calculator::application::window_calculation::WindowPolicy, String> {
        use astral_calculator::application::window_calculation::WindowPolicy;
        let mut policy = WindowPolicy::default();
        policy.timeout = std::time::Duration::from_millis(self.request_timeout_ms);
        policy.max_native = window_setting("ASTRAL_WINDOW_MAX_NATIVE", policy.max_native)?;
        policy.max_native_per_scope = window_setting(
            "ASTRAL_WINDOW_MAX_NATIVE_PER_SCOPE",
            policy.max_native_per_scope,
        )?;
        policy.max_block_seconds =
            window_setting("ASTRAL_WINDOW_BLOCK_SECONDS", policy.max_block_seconds)?;
        policy.limits.scope_count =
            window_setting("ASTRAL_WINDOW_SCOPE_COUNT", policy.limits.scope_count)?;
        policy.limits.global_count =
            window_setting("ASTRAL_WINDOW_GLOBAL_COUNT", policy.limits.global_count)?;
        policy.limits.scope_bytes =
            window_setting("ASTRAL_WINDOW_SCOPE_BYTES", policy.limits.scope_bytes)?;
        policy.limits.global_bytes =
            window_setting("ASTRAL_WINDOW_GLOBAL_BYTES", policy.limits.global_bytes)?;
        let ttl = window_setting("ASTRAL_WINDOW_TTL_SECONDS", policy.ttl.num_seconds())?;
        let retention = window_setting(
            "ASTRAL_WINDOW_RETENTION_SECONDS",
            policy.retention.num_seconds(),
        )?;
        if self.request_timeout_ms < 4
            || policy.max_native == 0
            || policy.max_native_per_scope == 0
            || !(1..=900).contains(&policy.max_block_seconds)
            || policy.limits.scope_count == 0
            || policy.limits.global_count == 0
            || policy.limits.scope_bytes == 0
            || policy.limits.global_bytes == 0
            || ttl <= 0
            || retention <= 0
            || ttl > 31_536_000
            || retention > 31_536_000
        {
            return Err("Invalid window policy.".into());
        }
        Ok(policy.with_retention_seconds(ttl, retention))
    }
}

fn window_setting<T: std::str::FromStr>(name: &str, default: T) -> Result<T, String> {
    match std::env::var(name) {
        Ok(value) => value.parse().map_err(|_| format!("Invalid {name}.")),
        Err(std::env::VarError::NotPresent) => Ok(default),
        Err(_) => Err(format!("Invalid {name}.")),
    }
}
