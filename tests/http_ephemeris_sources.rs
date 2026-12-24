use std::path::{Path, PathBuf};
use std::process::Command;

use axum::{body::Body, http::Request};
use serde_json::{json, Value};
use tower::ServiceExt;

use super::build_test_state;

fn source_dir() -> PathBuf {
    std::env::var_os("ASTRAL_EPHEMERIS_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap()
                .join("ephe/se-2026a")
        })
}

struct RecipeDir(PathBuf);
impl Drop for RecipeDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn child(dir: &Path, key: &str, mode: &str) -> String {
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "http_ephemeris_sources::http_source_replay",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("ASTRAL_EPHEMERIS_PATH", dir)
        .env("P3_HTTP_KEY", key)
        .env("P3_HTTP_MODE", mode)
        .env_remove("SE_EPHE_PATH")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "child failed: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find_map(|line| {
            line.split_once("P3_HTTP_RESULT=")
                .map(|(_, value)| value.to_owned())
        })
        .unwrap_or_else(|| {
            panic!(
                "missing marker: {}",
                String::from_utf8_lossy(&output.stdout)
            )
        })
}

#[test]
fn http_source_replay() {
    if std::env::var_os("P3_HTTP_MODE").is_some() {
        tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(http_child());
        return;
    }
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    std::fs::create_dir_all(&root).unwrap();
    for (index, removed, mode) in [
        (0, "semo_18.se1", "semo"),
        (1, "sepl_18.se1", "sepl"),
        (2, "seas_24.se1", "seas"),
    ] {
        let dir = RecipeDir(root.join(format!("p3-http-{}-{index}", std::process::id())));
        std::fs::create_dir(&dir.0).unwrap();
        for entry in std::fs::read_dir(source_dir()).unwrap().flatten() {
            if entry.path().extension().is_some_and(|ext| ext == "se1") {
                std::fs::copy(entry.path(), dir.0.join(entry.file_name())).unwrap();
            }
        }
        let key = format!("p3-http-{}-{index}", std::process::id());
        let first = child(&dir.0, &key, "warm");
        assert_ne!(first, "0");
        assert_eq!(first, child(&dir.0, &key, "warm"));
        std::fs::remove_file(dir.0.join(removed)).unwrap();
        let result = child(&dir.0, &key, mode);
        if mode == "seas" {
            assert_eq!(first, result);
        } else {
            assert_eq!(result, "refused");
        }
    }
}

async fn response(app: &axum::Router, request: Value) -> (u16, Value) {
    let mut builder = Request::post("/v1/internal/calculations/natal")
        .header("content-type", "application/json")
        .header("x-api-key", std::env::var("P3_HTTP_KEY").unwrap());
    if request["request"]["input"]["date"] == "2000-01-01"
        && request["request"]["input"]["location"]["latitude_deg"] == 48.8566
    {
        builder = builder.header("idempotency-key", std::env::var("P3_HTTP_KEY").unwrap());
    }
    let response = app
        .clone()
        .oneshot(builder.body(Body::from(request.to_string())).unwrap())
        .await
        .unwrap();
    let status = response.status().as_u16();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

async fn verify_capabilities(app: &axum::Router, key: &str, mode: &str) {
    let status = app
        .clone()
        .oneshot(
            Request::get("/v1/reference/status")
                .header("x-api-key", key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(status.status(), 200);
    let bytes = axum::body::to_bytes(status.into_body(), usize::MAX)
        .await
        .unwrap();
    let status: Value = serde_json::from_slice(&bytes).unwrap();
    let capabilities = status["checks"]["ephemeris_capabilities"]
        .as_array()
        .unwrap();
    let required_body = if mode == "semo" { 1 } else { 0 };
    assert!(
        capabilities.iter().any(|c| c["body"] == required_body
            && c["date"] == "1900-01-01"
            && c["available"] == (mode != "semo" && mode != "sepl")),
        "{capabilities:?}"
    );
    if mode == "seas" {
        assert!(
            capabilities
                .iter()
                .any(|c| c["body"] == 15 && c["date"] == "2500-01-01" && c["available"] == false),
            "{capabilities:?}"
        );
    }
}

async fn natal_request(pool: &sqlx::PgPool) -> Value {
    let version: i32 = sqlx::query_scalar(
        "SELECT id FROM astral_reference_versions WHERE version='calculation_2026_v1'",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    json!({
        "request_contract_version":"astro_engine_request_v2", "calculation_type":"natal",
        "request":{"subject_label":null,
            "selection":{"astrology_profile":"traditional","reference_version_id":version,"interpretation_profile_code":"natal_basic"},
            "input":{"date":"2000-01-01","precision":{"precision":"exact","time":"12:00:00","timezone":"UTC"},
                "location":{"latitude_deg":48.8566,"longitude_deg":2.3522},
                "systems":{"zodiacal_reference_system":"tropical","coordinate_reference_system":"geocentric","house_system":"placidus"}}},
        "projection_level":"expert","language_code":"fr"
    })
}

async fn verify_geometry_errors(app: &axum::Router, mut request: Value) {
    // The same server also exercises date coverage and polar geometry.
    request["request"]["input"]["date"] = json!("1750-01-01");
    request.as_object_mut().unwrap().remove("idempotency_key");
    let (code, body) = response(app, request.clone()).await;
    assert_eq!(code, 422, "{body}");
    assert_eq!(body["error"]["code"], "EPHEMERIS_OUT_OF_RANGE", "{body}");
    request["request"]["input"]["date"] = json!("2000-01-01");
    request["request"]["input"]["location"] = json!({"latitude_deg":69.65,"longitude_deg":18.96});
    let (code, body) = response(app, request.clone()).await;
    assert_eq!(code, 422, "{body}");
    assert_eq!(body["error"]["code"], "INVALID_HOUSE_GEOMETRY", "{body}");
    request["request"]["input"]["systems"]["house_system"] = json!("whole_sign");
    let (code, body) = response(app, request).await;
    assert_eq!(code, 200, "{body}");
}

async fn http_child() {
    let mode = std::env::var("P3_HTTP_MODE").unwrap();
    let key = std::env::var("P3_HTTP_KEY").unwrap();
    let mut state = build_test_state().await;
    state.config.api_key = Some(key.clone());
    let pool = state.pool.clone();
    let app = astral_calculator_http::build_app(state);
    verify_capabilities(&app, &key, &mode).await;
    let request = natal_request(&pool).await;
    let (code, body) = response(&app, request.clone()).await;
    if mode == "semo" || mode == "sepl" {
        assert_eq!(code, 503, "{body}");
        assert_eq!(body["error"]["code"], "EPHEMERIS_UNAVAILABLE", "{body}");
        let expected = if mode == "semo" {
            "semo_18.se1"
        } else {
            "sepl_18.se1"
        };
        assert_eq!(body["error"]["details"]["source_file"], expected, "{body}");
        println!("P3_HTTP_RESULT=refused");
        return;
    }
    assert_eq!(code, 200, "{body}");
    let id = body["calculation_result"]["chart_calculation_id"]
        .as_i64()
        .unwrap();
    if mode == "warm" {
        verify_geometry_errors(&app, request).await;
    }
    println!("P3_HTTP_RESULT={id}");
}
