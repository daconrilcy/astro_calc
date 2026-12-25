use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use astral_calculator::application::window_calculation::{hash_window_credential, WindowPolicy};
use astral_calculator::astrology::ephemeris::{
    EphemerisEngine, GeocentricSamples, SwissEphemerisEngine,
};
use astral_calculator::bootstrap::env::{ephemeris_path_from_env, runtime_options_from_env};
use astral_calculator::domain::{
    AspectDefinition, CalculatedChartFacts, CalculationReferenceData, ChartObject, HouseSystem,
    NatalChartInput,
};
use astral_calculator::runtime::{build_window_service, WindowService};
use astral_calculator::shared::error::RuntimeError;
use astral_calculator_http::{app::build_window_app, config::AppConfig, state::WindowHttpState};
use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const NATAL: &str = "/v1/internal/calculations/natal";
const SIMPLIFIED: &str = "/v1/internal/calculations/natal/simplified";
const SECRET: &str = "0123456789abcdef0123456789abcdef";
const OTHER: &str = "fedcba9876543210fedcba9876543210";

struct CountingSwiss {
    swiss: SwissEphemerisEngine,
    calls: Arc<AtomicU64>,
}

impl EphemerisEngine for CountingSwiss {
    fn geocentric_samples(
        &self,
        instant: chrono::DateTime<chrono::Utc>,
        bodies: &[i32],
    ) -> Result<GeocentricSamples, RuntimeError> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        self.swiss.geocentric_samples(instant, bodies)
    }

    fn check_sources(
        &self,
        input: &NatalChartInput,
        objects: &[ChartObject],
    ) -> Result<(), RuntimeError> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        self.swiss.check_sources(input, objects)
    }

    fn calculate_chart(
        &self,
        input: &NatalChartInput,
        objects: &[ChartObject],
        aspects: &[AspectDefinition],
        houses: &HouseSystem,
        references: &CalculationReferenceData,
    ) -> Result<CalculatedChartFacts, RuntimeError> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        self.swiss
            .calculate_chart(input, objects, aspects, houses, references)
    }
}

struct Setup {
    app: Router,
    service: Arc<WindowService<CountingSwiss>>,
    pool: PgPool,
    api_key: String,
    scope: String,
    version: i32,
    calls: Arc<AtomicU64>,
}

impl Setup {
    async fn new(policy: WindowPolicy, path: std::path::PathBuf) -> Self {
        let pool = crate::calculation_windows_guard::recipe_pool().await;
        let version = sqlx::query_scalar(
            "SELECT id FROM astral_reference_versions WHERE version='calculation_2026_v1'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let api_key = Uuid::new_v4().to_string();
        let scope = hash_window_credential("technical-client", &api_key);
        let mut config = AppConfig::from_env();
        config.api_key = Some(api_key.clone());
        config.request_timeout_ms = policy.timeout.as_millis() as u64;
        let calls = Arc::new(AtomicU64::new(0));
        let engine = CountingSwiss {
            swiss: SwissEphemerisEngine::new(path),
            calls: calls.clone(),
        };
        let service = Arc::new(build_window_service(
            pool.clone(),
            engine,
            runtime_options_from_env(),
            policy,
        ));
        let app = build_window_app(WindowHttpState {
            config,
            service: service.clone(),
        });
        Self {
            app,
            service,
            pool,
            api_key,
            scope,
            version,
            calls,
        }
    }

    fn request(&self, seconds: i64) -> Value {
        let end = chrono::NaiveDate::from_ymd_opt(2000, 1, 1)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            + chrono::Duration::seconds(seconds);
        json!({
            "subject_label": null,
            "selection": {"astrology_profile":"traditional","reference_version_id":self.version},
            "input": {
                "date":"2000-01-01",
                "precision":{"precision":"approximate","time":"12:00:00","timezone":"UTC",
                    "interval":{"start":"2000-01-01T12:00:00","end":end}},
                "location":null,
                "systems":{"zodiacal_reference_system":"tropical","coordinate_reference_system":"geocentric","house_system":"placidus"}
            }
        })
    }

    async fn post(
        &self,
        path: &str,
        key: &str,
        secret: &str,
        resume: bool,
        body: Value,
    ) -> (StatusCode, Value) {
        let mut builder = Request::post(path)
            .header("content-type", "application/json")
            .header("x-api-key", &self.api_key)
            .header("idempotency-key", key)
            .header("x-window-resume-secret", secret);
        if resume {
            builder = builder.header("x-window-resume", "true");
        }
        let request = builder.body(Body::from(body.to_string())).unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, body)
    }

    async fn cleanup(&self) {
        sqlx::query("DELETE FROM astral_calculation_windows WHERE scope_hash=$1")
            .bind(&self.scope)
            .execute(&self.pool)
            .await
            .unwrap();
    }

    async fn storage_bytes(&self) -> i64 {
        sqlx::query_scalar("SELECT coalesce(sum(stored_bytes),0)::bigint FROM astral_calculation_windows WHERE scope_hash=$1")
            .bind(&self.scope).fetch_one(&self.pool).await.unwrap()
    }
}

fn policy() -> WindowPolicy {
    WindowPolicy {
        max_block_seconds: 2,
        timeout: Duration::from_secs(60),
        ..WindowPolicy::default()
    }
}

fn ephe() -> std::path::PathBuf {
    ephemeris_path_from_env()
}

#[tokio::test]
async fn persisted_windows_restore_or_invalidate_before_reading_incompatible_progress() {
    let setup = Setup::new(policy(), ephe()).await;
    for (path, label) in [(NATAL, "natal"), (SIMPLIFIED, "simplified")] {
        let running = format!("{label}-running");
        let completed = format!("{label}-completed");
        let (status, body) = setup
            .post(path, &running, SECRET, false, setup.request(5))
            .await;
        assert_progress(status, &body, 0);
        let (status, body) = setup
            .post(path, &completed, SECRET, false, setup.request(1))
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let completed_result = body;

        // A newly constructed service reads the same persisted rows and credentials.
        let mut config = AppConfig::from_env();
        config.api_key = Some(setup.api_key.clone());
        config.request_timeout_ms = 60_000;
        let restarted = Arc::new(build_window_service(
            setup.pool.clone(),
            CountingSwiss {
                swiss: SwissEphemerisEngine::new(ephe()),
                calls: setup.calls.clone(),
            },
            runtime_options_from_env(),
            policy(),
        ));
        let app = build_window_app(WindowHttpState {
            config,
            service: restarted,
        });
        let post = |key: String, request: Value| {
            let app = app.clone();
            let api_key = setup.api_key.clone();
            let path = path.to_owned();
            async move {
                let request = Request::post(path)
                    .header("content-type", "application/json")
                    .header("x-api-key", api_key)
                    .header("idempotency-key", key)
                    .header("x-window-resume-secret", SECRET)
                    .header("x-window-resume", "true")
                    .body(Body::from(request.to_string()))
                    .unwrap();
                let response = app.oneshot(request).await.unwrap();
                let status = response.status();
                let bytes = response.into_body().collect().await.unwrap().to_bytes();
                (status, serde_json::from_slice::<Value>(&bytes).unwrap())
            }
        };
        let (status, body) = post(completed.clone(), setup.request(1)).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body, completed_result);
        let (status, body) = post(running.clone(), setup.request(5)).await;
        assert_progress(status, &body, 2);

        for key in [running, completed] {
            let key_hash = hash_window_credential("idempotency-key", &key);
            sqlx::query("UPDATE astral_calculation_windows SET versions_json=jsonb_set(versions_json,'{aggregation}','\"old-format\"'), aggregate_json='{\"window\":\"incompatible\"}'::jsonb WHERE scope_hash=$1 AND key_hash=$2")
                .bind(&setup.scope).bind(key_hash).execute(&setup.pool).await.unwrap();
            let seconds = if key.ends_with("running") { 5 } else { 1 };
            let (status, body) = post(key, setup.request(seconds)).await;
            assert_eq!(status, StatusCode::CONFLICT, "{body}");
            assert_eq!(body["error"]["code"], "WINDOW_VERSION_CHANGED");
            assert!(body.get("result").is_none());
        }
    }
    setup.cleanup().await;
}

fn assert_progress(status: StatusCode, body: &Value, previous: u64) -> u64 {
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    assert_eq!(body["status"], "progress");
    assert_eq!(body["resume"], true);
    assert_eq!(body["resume_instruction"]["method"], "POST");
    assert_eq!(body["resume_instruction"]["resume_header_value"], "true");
    assert!(body.get("result").is_none());
    assert!(body.get("facts").is_none());
    let cursor = body["cursor"].as_u64().unwrap();
    assert!(cursor > previous);
    cursor
}

#[tokio::test]
async fn calculation_windows_http_fold_and_conflict_before_reference_load() {
    let setup = Setup::new(policy(), ephe()).await;
    let mut request = setup.request(2);
    request["input"]["date"] = json!("2024-11-03");
    request["input"]["precision"] = json!({
        "precision": "approximate", "time": "02:00:00", "timezone": "America/New_York",
        "interval": {"start": "2024-11-03T01:15:00", "end": "2024-11-03T02:15:00"}
    });
    let (status, body) = setup
        .post(NATAL, "fold", SECRET, false, request.clone())
        .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    assert_eq!(body["total"], 6300);
    let aggregate: Value = sqlx::query_scalar(
        "SELECT aggregate_json FROM astral_calculation_windows WHERE scope_hash=$1 AND key_hash=$2",
    )
    .bind(&setup.scope)
    .bind(hash_window_credential("idempotency-key", "fold"))
    .fetch_one(&setup.pool)
    .await
    .unwrap();
    let segments = aggregate["window"].as_array().unwrap();
    assert_eq!(segments.len(), 2);
    assert_eq!(segments[0]["start"], "2024-11-03T05:15:00Z");
    assert_eq!(segments[0]["end"], "2024-11-03T06:00:00Z");
    assert_eq!(segments[1]["start"], "2024-11-03T06:15:00Z");
    assert_eq!(segments[1]["end"], "2024-11-03T07:15:00Z");
    let mut conflict = request.clone();
    conflict["selection"]["reference_version_id"] = json!(2147483647);
    let (status, _) = setup.post(NATAL, "fold", SECRET, true, conflict).await;
    assert_eq!(status, StatusCode::CONFLICT);
    for (date, zone, time, start, end) in [
        (
            "2024-03-10",
            "America/New_York",
            "03:30:00",
            "2024-03-10T02:15:00",
            "2024-03-10T04:00:00",
        ),
        (
            "2011-12-30",
            "Pacific/Apia",
            "12:00:00",
            "2011-12-30T00:00:00",
            "2011-12-31T00:00:00",
        ),
        (
            "2024-11-03",
            "America/New_York",
            "01:30:00",
            "2024-11-03T01:15:00",
            "2024-11-03T02:15:00",
        ),
    ] {
        let mut invalid = request.clone();
        invalid["input"]["date"] = json!(date);
        invalid["input"]["precision"] = json!({"precision":"approximate", "time":time, "timezone":zone,
            "interval":{"start":start,"end":end}});
        let (status, body) = setup.post(NATAL, "invalid", SECRET, false, invalid).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    }
    let (status, body) = setup.post(NATAL, "fold", SECRET, true, request).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    setup.cleanup().await;
}

#[tokio::test]
async fn calculation_windows_http_progress_access_conflicts_and_revalidation() {
    let setup = Setup::new(policy(), ephe()).await;
    let request = setup.request(5);
    let no_auth = Request::post(NATAL).body(Body::from("invalid")).unwrap();
    let response = setup.app.clone().oneshot(no_auth).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        setup
            .post(NATAL, "one", "short", false, request.clone())
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        setup
            .post(NATAL, "one", SECRET, false, json!({"bad":true}))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    let mut invalid = request.clone();
    invalid["input"]["precision"]["timezone"] = json!("Not/A_Zone");
    let (status, error) = setup.post(NATAL, "invalid", SECRET, false, invalid).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
    assert!(!error.to_string().contains(SECRET));
    let (status, body) = setup
        .post(NATAL, "one", SECRET, false, request.clone())
        .await;
    let mut cursor = assert_progress(status, &body, 0);
    let (status, _) = setup.post(NATAL, "one", OTHER, true, request.clone()).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, body) = setup
        .post(NATAL, "one", SECRET, true, setup.request(4))
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], "WINDOW_CONFLICT");
    let (status, body) = setup
        .post(NATAL, "one", SECRET, true, request.clone())
        .await;
    cursor = assert_progress(status, &body, cursor);
    let (status, completed) = setup
        .post(NATAL, "one", SECRET, true, request.clone())
        .await;
    assert_eq!(status, StatusCode::OK, "{completed}");
    assert_eq!(completed["status"], "complete");
    assert!(completed["result"]["facts"].is_object());
    assert!(cursor < 5);
    let (status, repeated) = setup
        .post(NATAL, "one", SECRET, true, request.clone())
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(completed, repeated);
    assert_eq!(
        setup
            .post(NATAL, "one", OTHER, true, request.clone())
            .await
            .0,
        StatusCode::FORBIDDEN
    );

    let key_hash = hash_window_credential("idempotency-key", "one");
    sqlx::query("UPDATE astral_calculation_windows SET touched_at=now()-interval '25 hours', expires_at=now()-interval '1 hour', purge_at=now()+interval '23 hours' WHERE scope_hash=$1 AND key_hash=$2")
        .bind(&setup.scope).bind(&key_hash).execute(&setup.pool).await.unwrap();
    assert_eq!(
        setup
            .post(NATAL, "one", SECRET, true, request.clone())
            .await
            .0,
        StatusCode::GONE
    );
    sqlx::query("UPDATE astral_calculation_windows SET touched_at=now()-interval '49 hours', expires_at=now()-interval '25 hours', purge_at=now()-interval '1 hour' WHERE scope_hash=$1 AND key_hash=$2")
        .bind(&setup.scope).bind(&key_hash).execute(&setup.pool).await.unwrap();
    assert_eq!(
        setup.post(NATAL, "one", SECRET, true, request).await.0,
        StatusCode::NOT_FOUND
    );
    let (status, body) = setup
        .post(SIMPLIFIED, "simplified", SECRET, false, setup.request(1))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["result"]["simplified"].is_object());
    setup.cleanup().await;
}

#[tokio::test]
async fn calculation_windows_http_quotas_shutdown_and_timeout() {
    let mut limits = policy();
    limits.limits.scope_count = 1;
    let setup = Setup::new(limits, ephe()).await;
    let (status, body) = setup
        .post(NATAL, "first", SECRET, false, setup.request(3))
        .await;
    assert_progress(status, &body, 0);
    assert_eq!(
        setup
            .post(NATAL, "second", SECRET, false, setup.request(3))
            .await
            .0,
        StatusCode::TOO_MANY_REQUESTS
    );
    setup.service.shutdown();
    let (status, body) = setup
        .post(NATAL, "first", SECRET, true, setup.request(3))
        .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"]["code"], "WINDOW_STOPPED");
    setup.cleanup().await;

    let mut global = policy();
    global.limits.global_bytes = 1;
    let setup = Setup::new(global, ephe()).await;
    let (status, body) = setup
        .post(NATAL, "global", SECRET, false, setup.request(1))
        .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"]["code"], "WINDOW_SATURATED");
    setup.cleanup().await;

    let mut short = policy();
    short.timeout = Duration::from_millis(4);
    let setup = Setup::new(short, ephe()).await;
    let (status, timeout_body) = setup
        .post(NATAL, "timeout", SECRET, false, setup.request(1))
        .await;
    assert_eq!(status, StatusCode::GATEWAY_TIMEOUT);
    assert_eq!(timeout_body["error"]["code"], "WINDOW_TIMEOUT");
    setup.cleanup().await;
}

#[tokio::test]
async fn calculation_windows_http_concurrent_progress_and_load() {
    let mut limits = policy();
    limits.max_block_seconds = 900;
    limits.timeout = Duration::from_secs(300);
    let setup = Setup::new(limits, ephe()).await;
    let request = setup.request(901);
    let start = Instant::now();
    let (a, b) = tokio::join!(
        setup.post(NATAL, "load", SECRET, false, request.clone()),
        setup.post(NATAL, "load", SECRET, false, request.clone())
    );
    let mut cursor = 0;
    for (status, body) in [&a, &b] {
        assert!(
            matches!(
                *status,
                StatusCode::ACCEPTED | StatusCode::TOO_MANY_REQUESTS
            ),
            "{status} {body}"
        );
        if *status == StatusCode::ACCEPTED {
            let value = body["cursor"].as_u64().unwrap();
            assert!(value > 0 && value <= 900);
            cursor = cursor.max(value);
        }
    }
    assert!(cursor > 0);
    let elapsed = start.elapsed();
    let stored = setup.storage_bytes().await;
    let calls = setup.calls.load(Ordering::Relaxed);
    let memory = process_memory_bytes().expect("process memory measurement required");
    eprintln!("window_load seconds=901 first_elapsed_ms={} cursor={} native_calls={} stored_bytes={} process_memory_bytes={:?}",
        elapsed.as_millis(), cursor, calls, stored, memory);
    assert!(stored > 0 && calls >= cursor);
    let start = Instant::now();
    let (status, body) = setup.post(NATAL, "load", SECRET, true, request).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["result"]["facts"].is_object());
    eprintln!(
        "window_load final_elapsed_ms={} native_calls_total={} stored_bytes={}",
        start.elapsed().as_millis(),
        setup.calls.load(Ordering::Relaxed),
        setup.storage_bytes().await
    );
    setup.cleanup().await;
}

/// Windows reports private committed bytes, Linux reports resident bytes (VmRSS).
/// These platform metrics have different meanings and are not directly comparable.
#[cfg(target_os = "windows")]
fn process_memory_bytes() -> Option<u64> {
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
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()?.trim().parse().ok()
}

#[cfg(target_os = "linux")]
fn process_memory_bytes() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let kib = status
        .lines()
        .find(|line| line.starts_with("VmRSS:"))?
        .split_whitespace()
        .nth(1)?
        .parse::<u64>()
        .ok()?;
    kib.checked_mul(1024)
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn process_memory_bytes() -> Option<u64> {
    None
}
mod corrections;

mod parallel;
