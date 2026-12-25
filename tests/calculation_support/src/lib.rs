use std::sync::Arc;

use astral_calculator::application::window_calculation::{WindowPolicy, hash_window_credential};
use astral_calculator::astrology::ephemeris::SwissEphemerisEngine;
use astral_calculator::domain::RuntimeOptions;
use astral_calculator::runtime::build_runtime_service;
use astral_calculator_http::{
    app::build_app_with_policy, config::AppConfig, schema_registry::SchemaRegistry, state::AppState,
};
use sqlx::PgPool;
use tokio::task::JoinHandle;

pub async fn start_calculator(
    pool: PgPool,
    api_key: &str,
    max_block_seconds: u64,
) -> (String, JoinHandle<()>) {
    assert_recipe_database(&pool).await;
    let mut config = AppConfig::from_env();
    config.api_key = Some(api_key.into());
    let registry = Arc::new(SchemaRegistry::from_dir(&config.schemas_dir).unwrap());
    let ephe = std::path::PathBuf::from(std::env::var_os("ASTRAL_EPHEMERIS_PATH").unwrap());
    let service = build_runtime_service(
        pool.clone(),
        SwissEphemerisEngine::new(ephe),
        RuntimeOptions::default(),
    );
    let calculator = build_app_with_policy(
        AppState {
            config,
            pool,
            service: Arc::new(service),
            schema_registry: registry,
        },
        WindowPolicy {
            max_block_seconds,
            ..WindowPolicy::default()
        },
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        axum::serve(listener, calculator).await.unwrap();
    });
    (url, server)
}

pub async fn remove_window(pool: &PgPool, key: &str) {
    assert_recipe_database(pool).await;
    sqlx::query("DELETE FROM astral_calculation_windows WHERE key_hash=$1")
        .bind(hash_window_credential("idempotency-key", key))
        .execute(pool)
        .await
        .unwrap();
}

async fn assert_recipe_database(pool: &PgPool) {
    let expected = std::env::var("ASTRAL_CALCULATION_TEST_DATABASE").unwrap();
    let (prefix, suffix) = expected.split_once('_').expect("recipe database name");
    assert!(
        prefix.starts_with('p')
            && prefix.len() > 1
            && prefix[1..].bytes().all(|c| c.is_ascii_digit())
    );
    assert!(
        !suffix.is_empty()
            && suffix
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_')
    );
    let identity: (String, String) = sqlx::query_as("SELECT current_database(), current_schema()")
        .fetch_one(pool)
        .await
        .unwrap();
    let actual = &identity.0;
    let private_copy = actual
        .strip_prefix(&format!("{expected}_q_"))
        .is_some_and(|suffix| suffix.len() == 32 && suffix.bytes().all(|c| c.is_ascii_hexdigit()));
    assert!(
        actual == &expected || private_copy,
        "unexpected recipe database: {actual}"
    );
    assert_eq!(identity.1, "public");
}

mod horoscope;
pub use horoscope::{HoroscopeLlmProbe, start_horoscope_llm};

pub mod natal_identity;

pub fn window_key_hash(key: &str) -> String {
    hash_window_credential("idempotency-key", key)
}
