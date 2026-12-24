use astral_calculator::application::window_calculation::hash_window_credential;
use axum::http::StatusCode;
use serde_json::{json, Value};
use tower::ServiceExt;

use super::calculation_facts_http::{
    assert_no_internal_data, assert_ok, post, HttpSetup, FACTS, NATAL, SECRET, SIMPLIFIED,
};

#[tokio::test]
async fn shared_native_budget_survives_abandoned_http_request() {
    use astral_calculator::application::window_calculation::WindowPolicy;
    let mut setup = HttpSetup::new().await;
    let original = setup.pool.clone();
    let schema = format!("p8_c1_{}", uuid::Uuid::new_v4().simple());
    let lock: i64 = 57_123_422;
    sqlx::query(&format!("CREATE SCHEMA {schema}"))
        .execute(&original)
        .await
        .unwrap();
    sqlx::raw_sql(&format!(
        r#"
        CREATE FUNCTION {schema}.gate() RETURNS boolean LANGUAGE plpgsql VOLATILE AS $$
        BEGIN PERFORM pg_advisory_xact_lock({lock}); RETURN true; END $$;
        CREATE VIEW {schema}.astral_chart_calculations AS
        SELECT * FROM public.astral_chart_calculations WHERE {schema}.gate()
    "#
    ))
    .execute(&original)
    .await
    .unwrap();
    let search = format!("SET search_path TO {schema}, public");
    let shadow = sqlx::postgres::PgPoolOptions::new()
        .max_connections(4)
        .after_connect(move |connection, _| {
            let search = search.clone();
            Box::pin(async move {
                sqlx::query(&search).execute(connection).await?;
                Ok(())
            })
        })
        .connect_with(std::env::var("DATABASE_URL").unwrap().parse().unwrap())
        .await
        .unwrap();
    setup.pool = shadow.clone();
    let app = setup.router_with_policy(
        &setup.key,
        WindowPolicy {
            max_native: 1,
            max_native_per_scope: 2,
            max_block_seconds: 2,
            ..WindowPolicy::default()
        },
    );
    let window = folded_request(&setup, false);
    let key = uuid::Uuid::new_v4().to_string();
    let (status, progress) = post(
        &app,
        NATAL,
        &window,
        Some(&setup.key),
        Some((&key, SECRET, false)),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{progress}");
    let mut tx = original.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(lock)
        .execute(&mut *tx)
        .await
        .unwrap();
    let pending_app = app.clone();
    let pending_key = setup.key.clone();
    let exact = setup.natal("modern", false);
    let pending =
        tokio::spawn(
            async move { post(&pending_app, NATAL, &exact, Some(&pending_key), None).await },
        );
    let waiting = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let blocked: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE wait_event_type = 'Lock' AND wait_event = 'advisory' AND query LIKE '%astral_chart_calculations%')"
            ).fetch_one(&original).await.unwrap();
            if blocked { break; }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    }).await;
    assert!(
        waiting.is_ok(),
        "native admission did not reach the gated chart query"
    );
    pending.abort();
    let _ = pending.await;
    let (status, denied) = post(
        &app,
        NATAL,
        &window,
        Some(&setup.key),
        Some((&key, SECRET, true)),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{denied}");
    for path in ["/v1/contracts", "/v1/reference/status", "/health/ready"] {
        let response = app
            .clone()
            .oneshot(
                axum::http::Request::get(path)
                    .header("x-api-key", &setup.key)
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE, "{path}");
    }
    assert_eq!(checkpoint(&setup, &key).await.1, 2);
    tx.rollback().await.unwrap();
    let resumed = tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            let response = post(
                &app,
                NATAL,
                &window,
                Some(&setup.key),
                Some((&key, SECRET, true)),
            )
            .await;
            if response.0 != StatusCode::SERVICE_UNAVAILABLE {
                break response;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(resumed.0, StatusCode::ACCEPTED, "{}", resumed.1);
    assert_eq!(resumed.1["cursor"], 4);
    sqlx::query("DELETE FROM astral_calculation_windows WHERE scope_hash=$1 AND key_hash=$2")
        .bind(setup.scope())
        .bind(hash_window_credential("idempotency-key", &key))
        .execute(&original)
        .await
        .unwrap();
    drop(app);
    shadow.close().await;
    sqlx::query(&format!("DROP SCHEMA {schema} CASCADE"))
        .execute(&original)
        .await
        .unwrap();
}

pub(super) fn folded_request(setup: &HttpSetup, simplified: bool) -> Value {
    let mut request = setup.natal("traditional", simplified);
    request["request"]["input"]["date"] = json!("2024-11-03");
    request["request"]["input"]["precision"] = json!({
        "precision":"approximate", "time":"01:15:00", "timezone":"America/New_York", "utc_offset_seconds":-14400,
        "interval":{"start":"2024-11-03T01:15:00","end":"2024-11-03T01:15:03"}
    });
    request["request"]["input"]["location"] = Value::Null;
    request
}

#[tokio::test]
async fn validation_accepts_location_free_windows_without_creating_work() {
    let setup = HttpSetup::new().await;
    let label = uuid::Uuid::new_v4().to_string();
    let mut exact_valid = setup.natal("traditional", false);
    exact_valid["request"]["subject_label"] = json!(label);
    let envelope =
        json!({"schema_version":exact_valid["request_contract_version"], "payload":exact_valid});
    let (status, body) = setup
        .post("/v1/internal/calculations/validate", &envelope)
        .await;
    assert_ok(status, &body);
    let charts: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM astral_chart_calculations WHERE input_data_json->>'subject_label'=$1",
    )
    .bind(&label)
    .fetch_one(&setup.pool)
    .await
    .unwrap();
    assert_eq!(charts, 0);
    for simplified in [false, true] {
        let request = folded_request(&setup, simplified);
        let envelope =
            json!({"schema_version":request["request_contract_version"], "payload":request});
        let (status, body) = setup
            .post("/v1/internal/calculations/validate", &envelope)
            .await;
        assert_ok(status, &body);
        assert_eq!(body["valid"], true);
    }
    let mut exact = setup.natal("traditional", false);
    exact["request"]["input"]["location"] = Value::Null;
    let envelope = json!({"schema_version":exact["request_contract_version"], "payload":exact});
    let (status, body) = setup
        .post("/v1/internal/calculations/validate", &envelope)
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let (status, body) = setup.post(NATAL, &exact).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let windows: i64 =
        sqlx::query_scalar("SELECT count(*) FROM astral_calculation_windows WHERE scope_hash=$1")
            .bind(setup.scope())
            .fetch_one(&setup.pool)
            .await
            .unwrap();
    assert_eq!(windows, 0);
}

async fn checkpoint(setup: &HttpSetup, key: &str) -> (String, i64, Value) {
    sqlx::query_as(
        "SELECT state, cursor, aggregate_json FROM astral_calculation_windows WHERE scope_hash=$1 AND key_hash=$2"
    ).bind(setup.scope()).bind(hash_window_credential("idempotency-key", key))
        .fetch_one(&setup.pool).await.unwrap()
}

#[tokio::test]
async fn disjoint_windows_resume_after_router_restart_and_match_single_block() {
    let setup = HttpSetup::new().await;
    for (path, simplified, version) in [
        (NATAL, false, "astro_engine_response_v2"),
        (SIMPLIFIED, true, "astro_simplified_natal_response_v2"),
        (FACTS, false, "astro_engine_response_v2"),
    ] {
        let input = folded_request(&setup, simplified);
        let key = uuid::Uuid::new_v4().to_string();
        let send = |app: axum::Router, id: String, resume: bool| {
            let input = input.clone();
            let api_key = setup.key.clone();
            async move {
                post(
                    &app,
                    path,
                    &input,
                    Some(&api_key),
                    Some((&id, SECRET, resume)),
                )
                .await
            }
        };
        let started = std::time::Instant::now();
        let (status, first) = send(setup.app.clone(), key.clone(), false).await;
        assert_eq!(status, StatusCode::ACCEPTED, "{first}");
        setup
            .registry
            .validate("calculation_progress_v1", &first)
            .unwrap();
        assert_eq!(first["status"], "progress");
        assert_eq!(first["total"], 6);
        assert!(first.get("result").is_none());
        assert_eq!(first["resume_instruction"]["path"], path);
        let (state, cursor, aggregate) = checkpoint(&setup, &key).await;
        assert_eq!((state.as_str(), cursor), ("running", 2));
        assert_eq!(aggregate["window"].as_array().unwrap().len(), 2);

        let (status, denied) = post(
            &setup.app,
            path,
            &input,
            Some(&setup.key),
            Some((&key, "fedcba9876543210fedcba9876543210", true)),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{denied}");
        let mut changed = input.clone();
        changed["projection_level"] = json!("expert");
        let (status, conflict) = post(
            &setup.app,
            path,
            &changed,
            Some(&setup.key),
            Some((&key, SECRET, true)),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT, "{conflict}");
        assert_eq!(checkpoint(&setup, &key).await.1, cursor);

        let restarted = setup.router(&setup.key);
        let (status, second) = send(restarted.clone(), key.clone(), true).await;
        assert_eq!(status, StatusCode::ACCEPTED, "{second}");
        assert_eq!(second["cursor"], 4);
        setup
            .registry
            .validate("calculation_progress_v1", &second)
            .unwrap();
        let (status, complete) = send(restarted.clone(), key.clone(), true).await;
        assert_ok(status, &complete);
        assert_eq!(complete["status"], "complete");
        assert_eq!(complete["response_contract_version"], version);
        assert_eq!(complete["result"]["facts"]["observed_seconds"], 6);
        assert_no_internal_data(&complete);
        let (status, replay) = send(restarted, key.clone(), true).await;
        assert_ok(status, &replay);
        assert_eq!(complete, replay);
        assert_eq!(checkpoint(&setup, &key).await.0, "completed");
        eprintln!(
            "window {path}: elapsed_ms={}",
            started.elapsed().as_millis()
        );

        let direct_key = uuid::Uuid::new_v4().to_string();
        let (status, direct) = send(
            setup.router_with_block(&setup.key, 900),
            direct_key.clone(),
            false,
        )
        .await;
        assert_ok(status, &direct);
        assert_eq!(complete["result"], direct["result"]);
        sqlx::query(
            "DELETE FROM astral_calculation_windows WHERE scope_hash=$1 AND key_hash IN ($2,$3)",
        )
        .bind(setup.scope())
        .bind(hash_window_credential("idempotency-key", &key))
        .bind(hash_window_credential("idempotency-key", &direct_key))
        .execute(&setup.pool)
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn windows_require_both_authentication_and_resume_credentials() {
    let setup = HttpSetup::new().await;
    let input = folded_request(&setup, false);
    for (key, credentials) in [
        (None, Some(("a", SECRET, false))),
        (Some(setup.key.as_str()), None),
        (Some(setup.key.as_str()), Some(("a", "short", false))),
    ] {
        let (status, body) = post(&setup.app, NATAL, &input, key, credentials).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    }
}

#[tokio::test]
async fn editorial_binding_failure_keeps_facts_and_windows_available() {
    use super::calculation_facts_http::SECRET;
    use astral_calculator::application::ports::{
        CalculationTransactionManager, CandidateChartStore,
    };
    use astral_calculator::infra::db::calculation_repository::CalculationRepository;

    let mut setup = HttpSetup::new().await;
    let original = setup.pool.clone();
    let schema = format!("p8_c2_{}", uuid::Uuid::new_v4().simple());
    sqlx::query(&format!("CREATE SCHEMA {schema}"))
        .execute(&original)
        .await
        .unwrap();
    let definition = format!(
        r#"
        CREATE FUNCTION {schema}.astral_projection_catalog_snapshot(v integer)
        RETURNS jsonb LANGUAGE sql STABLE AS $$
          SELECT jsonb_set(public.astral_projection_catalog_snapshot(v),
            '{{astral_projection_label_definitions,0,label_template_en}}',
            '"p8 unavailable editorial label"'::jsonb)
        $$"#
    );
    sqlx::query(&definition).execute(&original).await.unwrap();
    let search = format!("SET search_path TO {schema}, public");
    let shadow = sqlx::postgres::PgPoolOptions::new()
        .max_connections(4)
        .after_connect(move |connection, _| {
            let search = search.clone();
            Box::pin(async move {
                sqlx::query(&search).execute(connection).await?;
                Ok(())
            })
        })
        .connect_with(std::env::var("DATABASE_URL").unwrap().parse().unwrap())
        .await
        .unwrap();
    let repo = CalculationRepository::new(shadow.clone());
    let mut tx = repo.begin().await.unwrap();
    assert!(repo
        .candidate_fact_reference(&mut tx, setup.version)
        .await
        .is_ok());
    assert!(repo
        .candidate_projection_reference(&mut tx, setup.version)
        .await
        .is_err());
    tx.rollback().await.unwrap();

    let request = setup.natal("traditional", false);
    let (status, initial) = setup.post(FACTS, &request).await;
    assert_ok(status, &initial);
    let window = super::calculation_facts_http_window::folded_request(&setup, false);
    let key = uuid::Uuid::new_v4().to_string();
    let (status, progress) = post(
        &setup.app,
        NATAL,
        &window,
        Some(&setup.key),
        Some((&key, SECRET, false)),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{progress}");

    setup.pool = shadow.clone();
    let app = setup.router(&setup.key);
    let (status, reread) = post(&app, FACTS, &request, Some(&setup.key), None).await;
    assert_ok(status, &reread);
    assert_eq!(initial, reread);
    let modern = setup.natal("modern", false);
    let (status, fresh) = post(&app, FACTS, &modern, Some(&setup.key), None).await;
    assert_ok(status, &fresh);
    let (status, failed) = post(&app, NATAL, &request, Some(&setup.key), None).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{failed}");
    let (status, resumed) = post(
        &app,
        NATAL,
        &window,
        Some(&setup.key),
        Some((&key, SECRET, true)),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{resumed}");
    assert_eq!(resumed["cursor"], 4);
    let (status, completed) = post(
        &app,
        NATAL,
        &window,
        Some(&setup.key),
        Some((&key, SECRET, true)),
    )
    .await;
    assert_ok(status, &completed);
    assert_eq!(completed["result"]["facts"]["observed_seconds"], 6);
    sqlx::raw_sql(&format!(
        "CREATE FUNCTION {schema}.unavailable() RETURNS boolean LANGUAGE plpgsql AS $$
         BEGIN RAISE EXCEPTION 'signal catalogue unavailable'; END $$;
         CREATE VIEW {schema}.astral_chart_object_signal_profiles AS
         SELECT id, reference_version_id, chart_object_id, position_priority_base,
           angle_priority_base, CASE WHEN chart_object_id=1 THEN 0.9::numeric ELSE source_weight END AS source_weight,
           notes FROM public.astral_chart_object_signal_profiles"
    )).execute(&original).await.unwrap();
    for unavailable in [false, true] {
        if unavailable {
            sqlx::query(&format!(
                "CREATE OR REPLACE VIEW {schema}.astral_chart_object_signal_profiles AS
                 SELECT id, reference_version_id, chart_object_id, position_priority_base,
                   angle_priority_base, CASE WHEN {schema}.unavailable() THEN source_weight ELSE source_weight END AS source_weight,
                   notes FROM public.astral_chart_object_signal_profiles"
            )).execute(&original).await.unwrap();
        }
        let live = sqlx::query_scalar::<_, f64>(&format!(
            "SELECT source_weight::float8 FROM {schema}.astral_chart_object_signal_profiles
             WHERE chart_object_id=1"
        ))
        .fetch_one(&original)
        .await;
        if unavailable {
            assert!(live.is_err());
        } else {
            assert_eq!(live.unwrap(), 0.9);
        }
        let body = if unavailable {
            "BEGIN RAISE EXCEPTION 'signal catalogue unavailable'; END"
        } else {
            "DECLARE s jsonb; BEGIN
             s := public.astral_projection_catalog_snapshot(v);
             RETURN jsonb_set(s, '{astral_chart_object_signal_profiles}',
               (SELECT jsonb_agg(CASE WHEN e->>'chart_object_id' = '1'
                 THEN jsonb_set(e, '{source_weight}', '0.9') ELSE e END ORDER BY n)
                FROM jsonb_array_elements(s->'astral_chart_object_signal_profiles')
                  WITH ORDINALITY AS x(e,n))); END"
        };
        let definition = format!(
            "CREATE OR REPLACE FUNCTION {schema}.astral_projection_catalog_snapshot(v integer)
             RETURNS jsonb LANGUAGE plpgsql STABLE AS $body$ {body} $body$"
        );
        sqlx::query(&definition).execute(&original).await.unwrap();
        let (status, reread) = post(&app, FACTS, &request, Some(&setup.key), None).await;
        assert_ok(status, &reread);
        assert_eq!(initial, reread);
        assert_eq!(reread["dictionary"]["objects"]["1"]["source_weight"], 1.0);
        let mut fresh_request = modern.clone();
        fresh_request["request"]["subject_label"] = json!(uuid::Uuid::new_v4().to_string());
        let (status, fresh) = post(&app, FACTS, &fresh_request, Some(&setup.key), None).await;
        assert_ok(status, &fresh);
        let (status, failed) = post(&app, NATAL, &request, Some(&setup.key), None).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{failed}");
        let key = uuid::Uuid::new_v4().to_string();
        for (resume, expected) in [(false, 2), (true, 4), (true, 6)] {
            let (status, result) = post(
                &app,
                NATAL,
                &window,
                Some(&setup.key),
                Some((&key, SECRET, resume)),
            )
            .await;
            if expected < 6 {
                assert_eq!(status, StatusCode::ACCEPTED, "{result}");
                assert_eq!(result["cursor"], expected);
            } else {
                assert_ok(status, &result);
                assert_eq!(result["result"]["facts"]["observed_seconds"], 6);
            }
        }
        sqlx::query(
            "DELETE FROM astral_calculation_windows WHERE scope_hash = $1 AND key_hash = $2",
        )
        .bind(setup.scope())
        .bind(
            astral_calculator::application::window_calculation::hash_window_credential(
                "idempotency-key",
                &key,
            ),
        )
        .execute(&original)
        .await
        .unwrap();
    }
    sqlx::query("DELETE FROM astral_calculation_windows WHERE scope_hash = $1 AND key_hash = $2")
        .bind(setup.scope())
        .bind(
            astral_calculator::application::window_calculation::hash_window_credential(
                "idempotency-key",
                &key,
            ),
        )
        .execute(&original)
        .await
        .unwrap();
    drop(app);
    shadow.close().await;
    sqlx::query(&format!("DROP SCHEMA {schema} CASCADE"))
        .execute(&original)
        .await
        .unwrap();
}
