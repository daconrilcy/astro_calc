use super::*;

use astral_calculator::domain::{
    AspectDefinition, CalculatedChartFacts, CalculationReferenceData, ChartObject, HouseSystem,
    NatalChartInput,
};
use astral_calculator::runtime::windows::build_window_service_with_resolution_hook;
use std::sync::atomic::AtomicBool;
use std::sync::{Condvar, Mutex};
use tokio::sync::Notify;

async fn post_to(
    app: Router,
    api_key: String,
    key: &str,
    body: Value,
    resume: bool,
) -> (StatusCode, Value) {
    let mut request = Request::post(NATAL)
        .header("content-type", "application/json")
        .header("x-api-key", api_key)
        .header("idempotency-key", key)
        .header("x-window-resume-secret", SECRET);
    if resume {
        request = request.header("x-window-resume", "true");
    }
    let response = app
        .oneshot(request.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let body =
        serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap();
    (status, body)
}

fn app_for<N, E, W>(
    service: Arc<
        astral_calculator::application::window_calculation::WindowCalculationService<N, E, W>,
    >,
    api_key: &str,
) -> Router
where
    N: astral_calculator::application::ports::WindowPreparation + 'static,
    E: EphemerisEngine + Send + Sync + 'static,
    W: astral_calculator::application::ports::WindowStore + 'static,
{
    let mut config = AppConfig::from_env();
    config.api_key = Some(api_key.into());
    config.request_timeout_ms = 60_000;
    build_window_app(WindowHttpState { config, service })
}

#[tokio::test]
async fn civil_resolution_saturation_is_distinct_from_references() {
    let setup = Setup::new(policy(), ephe()).await;
    let entered = Arc::new(Notify::new());
    let release = Arc::new((Mutex::new(false), Condvar::new()));
    let first = Arc::new(AtomicBool::new(true));
    let hook = {
        let entered = entered.clone();
        let release = release.clone();
        Arc::new(move || {
            if first.swap(false, Ordering::AcqRel) {
                entered.notify_one();
                let guard = release.0.lock().unwrap();
                let _guard = release
                    .1
                    .wait_timeout_while(guard, Duration::from_secs(30), |v| !*v)
                    .unwrap();
            }
        })
    };
    let mut limits = policy();
    limits.max_native = 1;
    let service = Arc::new(build_window_service_with_resolution_hook(
        setup.pool.clone(),
        SwissEphemerisEngine::new(ephe()),
        runtime_options_from_env(),
        limits,
        hook,
    ));
    let app = app_for(service.clone(), &setup.api_key);
    let running = tokio::spawn(post_to(
        app.clone(),
        setup.api_key.clone(),
        "resolving",
        setup.request(3),
        false,
    ));
    tokio::time::timeout(Duration::from_secs(15), entered.notified())
        .await
        .unwrap();
    let (status, body) = post_to(
        app,
        setup.api_key.clone(),
        "saturated",
        setup.request(3),
        false,
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(body["error"]["code"], "WINDOW_SATURATED");
    *release.0.lock().unwrap() = true;
    release.1.notify_all();
    let (status, body) = running.await.unwrap();
    assert_progress(status, &body, 0);
    service.shutdown();
    let failed = Arc::new(build_window_service_with_resolution_hook(
        setup.pool.clone(),
        SwissEphemerisEngine::new(ephe()),
        runtime_options_from_env(),
        limits,
        Arc::new(|| panic!("injected resolution failure")),
    ));
    let (status, body) = post_to(
        app_for(failed.clone(), &setup.api_key),
        setup.api_key.clone(),
        "failed-task",
        setup.request(1),
        false,
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(body["error"]["code"], "WINDOW_TASK_UNAVAILABLE");
    failed.shutdown();
    setup.cleanup().await;
}

struct LosingSwiss {
    swiss: SwissEphemerisEngine,
    file: std::path::PathBuf,
    last: chrono::DateTime<chrono::Utc>,
    removed: Arc<AtomicBool>,
}

impl EphemerisEngine for LosingSwiss {
    fn geocentric_samples(
        &self,
        instant: chrono::DateTime<chrono::Utc>,
        bodies: &[i32],
    ) -> Result<GeocentricSamples, RuntimeError> {
        self.swiss.geocentric_samples(instant, bodies)
    }

    fn calculate_chart(
        &self,
        input: &NatalChartInput,
        objects: &[ChartObject],
        aspects: &[AspectDefinition],
        houses: &HouseSystem,
        references: &CalculationReferenceData,
    ) -> Result<CalculatedChartFacts, RuntimeError> {
        let facts = self
            .swiss
            .calculate_chart(input, objects, aspects, houses, references)?;
        if input.birth_datetime_utc == self.last && !self.removed.swap(true, Ordering::AcqRel) {
            std::fs::remove_file(&self.file).unwrap();
        }
        Ok(facts)
    }
}

#[tokio::test]
async fn source_lost_after_final_sample_never_commits_completion() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("tmp_target")
        .join(format!("p6-final-source-{}", Uuid::new_v4()));
    std::fs::create_dir(&dir).unwrap();
    for entry in std::fs::read_dir(ephe()).unwrap() {
        let entry = entry.unwrap();
        if entry.path().extension().is_some_and(|ext| ext == "se1") {
            std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
        }
    }
    let setup = Setup::new(policy(), dir.clone()).await;
    let file = dir.join("semo_18.se1");
    let saved = std::fs::read(&file).unwrap();
    let removed = Arc::new(AtomicBool::new(false));
    let engine = LosingSwiss {
        swiss: SwissEphemerisEngine::new(&dir),
        file: file.clone(),
        last: "2000-01-01T12:00:02Z".parse().unwrap(),
        removed: removed.clone(),
    };
    let service = Arc::new(build_window_service(
        setup.pool.clone(),
        engine,
        runtime_options_from_env(),
        policy(),
    ));
    let app = app_for(service.clone(), &setup.api_key);
    let mut request = setup.request(3);
    request["input"]["location"] = json!({"latitude_deg":48.8566,"longitude_deg":2.3522});
    let (status, body) = post_to(
        app.clone(),
        setup.api_key.clone(),
        "last-source",
        request.clone(),
        false,
    )
    .await;
    assert_eq!(assert_progress(status, &body, 0), 2);
    assert!(!removed.load(Ordering::Acquire));
    let (status, body) = post_to(
        app,
        setup.api_key.clone(),
        "last-source",
        request.clone(),
        true,
    )
    .await;
    assert!(removed.load(Ordering::Acquire));
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(body["error"]["code"], "WINDOW_SOURCE_UNAVAILABLE");
    assert!(body.get("result").is_none() && body.get("facts").is_none());
    let (state, empty): (String, bool) = sqlx::query_as(
        "SELECT state, aggregate_json IS NULL FROM astral_calculation_windows WHERE scope_hash=$1 AND key_hash=$2",
    ).bind(&setup.scope).bind(hash_window_credential("idempotency-key", "last-source"))
        .fetch_one(&setup.pool).await.unwrap();
    assert_eq!(state, "invalidated");
    assert!(empty);
    std::fs::write(&file, saved).unwrap();
    let (status, body) = setup
        .post(NATAL, "last-source", SECRET, true, request)
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert!(body.get("result").is_none());
    service.shutdown();
    setup.cleanup().await;
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn calculation_windows_http_distinguishes_invalid_causes() {
    let setup = Setup::new(policy(), ephe()).await;
    for (field, value, code) in [
        (
            "precision",
            json!({"precision":"unknown","timezone":"Europe/Atlantis"}),
            "WINDOW_INVALID_TIMEZONE",
        ),
        (
            "precision",
            json!({"precision":"approximate","time":"12:00:00","timezone":"UTC",
            "interval":{"start":"2000-01-01T13:00:00","end":"2000-01-01T14:00:00"}}),
            "WINDOW_INVALID_INTERVAL",
        ),
        (
            "systems",
            json!({"zodiacal_reference_system":"sidereal","coordinate_reference_system":"geocentric","house_system":"placidus"}),
            "WINDOW_INVALID_SYSTEM",
        ),
        (
            "location",
            json!({"latitude_deg":91.0,"longitude_deg":0.0}),
            "WINDOW_INVALID_LOCATION",
        ),
        (
            "location",
            json!({"latitude_deg":69.65,"longitude_deg":18.96}),
            "WINDOW_INVALID_GEOMETRY",
        ),
    ] {
        let mut request = setup.request(1);
        request["input"][field] = value;
        let (status, body) = setup.post(NATAL, code, SECRET, false, request).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{code}: {body}");
        assert_eq!(body["error"]["code"], code, "{body}");
        assert!(body["error"]["details"]["field"].is_string());
    }
    let mut old = setup.request(1);
    old["input"]["date"] = json!("1750-01-01");
    old["input"]["precision"]["interval"] = json!({
        "start":"1750-01-01T12:00:00", "end":"1750-01-01T12:00:01"
    });
    let (status, body) = setup.post(NATAL, "coverage", SECRET, false, old).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["code"], "WINDOW_OUTSIDE_COVERAGE", "{body}");
    setup.cleanup().await;
}

#[tokio::test]
async fn calculation_windows_http_source_lost_on_last_block() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("tmp_target")
        .join(format!("p6-http-ephe-{}", Uuid::new_v4()));
    std::fs::create_dir(&dir).unwrap();
    for entry in std::fs::read_dir(ephe()).unwrap() {
        let entry = entry.unwrap();
        if entry.path().extension().is_some_and(|ext| ext == "se1") {
            std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
        }
    }
    let setup = Setup::new(policy(), dir.clone()).await;
    let complete_request = setup.request(1);
    let (complete_status, complete_body) = setup
        .post(NATAL, "completed", SECRET, false, complete_request.clone())
        .await;
    assert_eq!(complete_status, StatusCode::OK, "{complete_body}");
    let request = setup.request(3);
    let (status, body) = setup
        .post(NATAL, "source", SECRET, false, request.clone())
        .await;
    assert_progress(status, &body, 0);
    for entry in std::fs::read_dir(&dir).unwrap() {
        std::fs::remove_file(entry.unwrap().path()).unwrap();
    }
    let (status, body) = setup
        .post(NATAL, "source", SECRET, true, request.clone())
        .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(body["error"]["code"], "WINDOW_SOURCE_UNAVAILABLE");
    assert!(body.get("result").is_none());
    let (status, body) = setup
        .post(NATAL, "completed", SECRET, true, complete_request)
        .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert!(body.get("result").is_none());
    setup.cleanup().await;
    std::fs::remove_dir(&dir).unwrap();
}

#[tokio::test]
async fn calculation_windows_http_version_change_invalidates() {
    let setup = Setup::new(policy(), ephe()).await;
    let request = setup.request(3);
    let (status, body) = setup
        .post(NATAL, "version", SECRET, false, request.clone())
        .await;
    assert_progress(status, &body, 0);

    let mut options = runtime_options_from_env();
    options.engine_version.push_str("-changed");
    let schema = format!("p6_unavailable_{}", Uuid::new_v4().simple());
    sqlx::query(&format!("CREATE SCHEMA {schema}"))
        .execute(&setup.pool)
        .await
        .unwrap();
    sqlx::query(&format!(
        "CREATE VIEW {schema}.astral_calculation_profiles AS SELECT * FROM public.astral_calculation_profiles WHERE false"
    )).execute(&setup.pool).await.unwrap();
    let search_path = format!("SET search_path TO {schema}, public");
    let unavailable = sqlx::postgres::PgPoolOptions::new()
        .max_connections(4)
        .after_connect(move |connection, _| {
            let query = search_path.clone();
            Box::pin(async move {
                sqlx::query(&query).execute(connection).await?;
                Ok(())
            })
        })
        .connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let engine = CountingSwiss {
        swiss: SwissEphemerisEngine::new(ephe()),
        calls: setup.calls.clone(),
    };
    let service = Arc::new(build_window_service(
        unavailable.clone(),
        engine,
        options,
        policy(),
    ));
    let mut config = AppConfig::from_env();
    config.api_key = Some(setup.api_key.clone());
    config.request_timeout_ms = 60_000;
    let changed = build_window_app(WindowHttpState {
        config,
        service: service.clone(),
    });
    let request_http = Request::post(NATAL)
        .header("content-type", "application/json")
        .header("x-api-key", &setup.api_key)
        .header("idempotency-key", "version")
        .header("x-window-resume-secret", SECRET)
        .header("x-window-resume", "true")
        .body(Body::from(request.to_string()))
        .unwrap();
    let response = changed.clone().oneshot(request_http).await.unwrap();
    assert_eq!(response.status(), StatusCode::CONFLICT);
    let body: Value =
        serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(body["error"]["code"], "WINDOW_VERSION_CHANGED");
    let no_references = Request::post(NATAL)
        .header("content-type", "application/json")
        .header("x-api-key", &setup.api_key)
        .header("idempotency-key", "unavailable-references")
        .header("x-window-resume-secret", SECRET)
        .body(Body::from(request.to_string()))
        .unwrap();
    let response = changed.oneshot(no_references).await.unwrap();
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    let body: Value =
        serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(body["error"]["code"], "WINDOW_REFERENCES_UNAVAILABLE");
    assert_eq!(
        setup
            .post(NATAL, "version", SECRET, true, request.clone())
            .await
            .0,
        StatusCode::CONFLICT
    );
    let (status, body) = setup
        .post(NATAL, "new-version", SECRET, false, request)
        .await;
    assert_progress(status, &body, 0);
    service.shutdown();
    unavailable.close().await;
    sqlx::query(&format!("DROP SCHEMA {schema} CASCADE"))
        .execute(&setup.pool)
        .await
        .unwrap();
    setup.cleanup().await;
}

#[tokio::test]
async fn calculation_windows_rejects_truncated_completed_tracks() {
    let setup = Setup::new(policy(), ephe()).await;
    for field in [
        "longitude",
        "cusp",
        "speed",
        "latitude",
        "altitude",
        "strength",
        "pair",
    ] {
        let key = format!("truncated-{field}");
        let mut request = setup.request(1);
        request["input"]["location"] = json!({"latitude_deg":48.8566,"longitude_deg":2.3522});
        let (status, body) = setup
            .post(NATAL, &key, SECRET, false, request.clone())
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let key_hash = hash_window_credential("idempotency-key", &key);
        let mut aggregate: Value = sqlx::query_scalar(
            "SELECT aggregate_json FROM astral_calculation_windows WHERE scope_hash=$1 AND key_hash=$2"
        ).bind(&setup.scope).bind(&key_hash).fetch_one(&setup.pool).await.unwrap();
        let measures = aggregate["accumulator"]["measures"]
            .as_object_mut()
            .unwrap();
        let track = measures
            .keys()
            .find(|k| match field {
                "cusp" => k.starts_with("cusp/") && k.ends_with("/longitude"),
                "strength" => k.starts_with("aspect/") && k.ends_with("/strength"),
                "pair" => k.starts_with("aspect/") && k.ends_with("/orb"),
                _ => k.starts_with("position/") && k.ends_with(&format!("/{field}")),
            })
            .unwrap_or_else(|| panic!("missing test track {field}"))
            .clone();
        measures.remove(&track);
        if field == "pair" {
            let state = track.strip_suffix("/orb").unwrap();
            let measures = aggregate["accumulator"]["measures"]
                .as_object_mut()
                .unwrap();
            measures.remove(&format!("{state}/strength"));
            aggregate["accumulator"]["states"]
                .as_object_mut()
                .unwrap()
                .remove(state);
        } else {
            // Recompute the integrity digest to exercise the track validator itself.
            let mut content = json!([aggregate["window"], aggregate["accumulator"]]);
            normalize_test_numbers(&mut content);
            let content = content.to_string();
            aggregate["digest"] = json!(hash_window_credential("window-progress", &content));
        }
        sqlx::query("UPDATE astral_calculation_windows SET aggregate_json=$3 WHERE scope_hash=$1 AND key_hash=$2")
            .bind(&setup.scope).bind(&key_hash).bind(aggregate).execute(&setup.pool).await.unwrap();
        let (status, body) = setup.post(NATAL, &key, SECRET, true, request).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{field}: {body}");
        assert!(body.get("result").is_none());
    }
    setup.cleanup().await;
}

fn normalize_test_numbers(value: &mut Value) {
    match value {
        Value::Number(number) => {
            if let Some(number) = number.as_f64() {
                if let Some(normalized) =
                    serde_json::Number::from_f64(if number == 0.0 { 0.0 } else { number })
                {
                    *value = Value::Number(normalized);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(normalize_test_numbers),
        Value::Object(items) => items.values_mut().for_each(normalize_test_numbers),
        _ => {}
    }
}
