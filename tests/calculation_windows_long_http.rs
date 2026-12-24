use std::sync::Arc;
use std::time::{Duration, Instant};

use astral_calculator::application::window_calculation::{hash_window_credential, WindowPolicy};
use astral_calculator::astrology::ephemeris::SwissEphemerisEngine;
use astral_calculator::bootstrap::env::{ephemeris_path_from_env, runtime_options_from_env};
use astral_calculator::runtime::build_window_service;
use astral_calculator_http::{app::build_window_app, config::AppConfig, state::WindowHttpState};
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

#[cfg(target_os = "windows")]
fn memory_bytes() -> Option<u64> {
    let output = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!(
                "(Get-Process -Id {}).PrivateMemorySize64",
                std::process::id()
            ),
        ])
        .output()
        .ok()?;
    String::from_utf8(output.stdout).ok()?.trim().parse().ok()
}

#[cfg(target_os = "linux")]
fn memory_bytes() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let rss = status.lines().find(|line| line.starts_with("VmRSS:"))?;
    rss.split_whitespace()
        .nth(1)?
        .parse::<u64>()
        .ok()?
        .checked_mul(1024)
}

#[tokio::test]
async fn http_fifty_hours_without_location() {
    let pool = crate::calculation_windows_guard::recipe_pool().await;
    let version: i32 = sqlx::query_scalar(
        "SELECT id FROM astral_reference_versions WHERE version='calculation_2026_v1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let api_key = Uuid::new_v4().to_string();
    let scope = hash_window_credential("technical-client", &api_key);
    let key = hash_window_credential("idempotency-key", "fifty-hours");
    let policy = WindowPolicy {
        max_block_seconds: 900,
        timeout: Duration::from_secs(300),
        ..WindowPolicy::default()
    };
    let service = Arc::new(build_window_service(
        pool.clone(),
        SwissEphemerisEngine::new(ephemeris_path_from_env()),
        runtime_options_from_env(),
        policy,
    ));
    let mut config = AppConfig::from_env();
    config.api_key = Some(api_key.clone());
    config.request_timeout_ms = 300_000;
    let app = build_window_app(WindowHttpState {
        config,
        service: service.clone(),
    });
    let body = json!({
        "selection":{"astrology_profile":"traditional","reference_version_id":version},
        "input":{"date":"2000-01-01","precision":{"precision":"unknown","timezone":null},
            "location":null,"systems":{"zodiacal_reference_system":"tropical",
            "coordinate_reference_system":"geocentric","house_system":"placidus"}}
    })
    .to_string();
    let start = Instant::now();
    let mut cursor = 0;
    let mut peak_memory = memory_bytes().expect("memory measurement required");
    let mut peak_storage = 0i64;
    let mut response_bytes = 0usize;
    let mut calls = 0;
    loop {
        calls += 1;
        let mut request = Request::post("/v1/internal/calculations/natal")
            .header("content-type", "application/json")
            .header("x-api-key", &api_key)
            .header("idempotency-key", "fifty-hours")
            .header("x-window-resume-secret", "0123456789abcdef0123456789abcdef");
        if calls > 1 {
            request = request.header("x-window-resume", "true");
        }
        let response = app
            .clone()
            .oneshot(request.body(Body::from(body.clone())).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        response_bytes += bytes.len();
        let value: Value = serde_json::from_slice(&bytes).unwrap();
        if calls % 20 == 0 {
            peak_memory = peak_memory.max(memory_bytes().expect("memory measurement required"));
        }
        let stored: i64 = sqlx::query_scalar(
            "SELECT coalesce(sum(pg_column_size(aggregate_json)),0)::bigint FROM astral_calculation_windows WHERE scope_hash=$1 AND key_hash=$2"
        ).bind(&scope).bind(&key).fetch_one(&pool).await.unwrap();
        peak_storage = peak_storage.max(stored);
        if status == StatusCode::OK {
            assert_eq!(calls, 200);
            assert_eq!(value["result"]["facts"]["observed_seconds"], 180_000);
            assert_eq!(value["result"]["resolution_seconds"], 1);
            let segments = value["result"]["window"].as_array().unwrap();
            assert_eq!(segments.len(), 1);
            assert_eq!(segments[0]["start"], "1999-12-31T10:00:00Z");
            assert_eq!(segments[0]["end"], "2000-01-02T12:00:00Z");
            break;
        }
        assert_eq!(status, StatusCode::ACCEPTED, "{value}");
        let next = value["cursor"].as_u64().unwrap();
        assert_eq!(next, cursor + 900);
        assert_eq!(value["total"], 180_000);
        assert!(value.get("result").is_none() && value.get("facts").is_none());
        assert_eq!(value["resume_instruction"]["method"], "POST");
        cursor = next;
        assert!(calls < 200);
    }
    eprintln!("window_http_50h elapsed_ms={} calls={} response_bytes={} peak_pg_bytes={} peak_process_bytes={}",
        start.elapsed().as_millis(), calls, response_bytes, peak_storage, peak_memory);
    service.shutdown();
    sqlx::query("DELETE FROM astral_calculation_windows WHERE scope_hash=$1")
        .bind(scope)
        .execute(&pool)
        .await
        .unwrap();
}
