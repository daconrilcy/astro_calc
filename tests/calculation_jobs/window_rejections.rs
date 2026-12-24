use super::harness::{id, unique, Harness, API_KEY, SECRET_A};
use super::{provider, proxy::Proxy};

use astral_llm_infra::{
    canonical_json_hash::canonical_json_hash, CalculatorClient, MercurePublisher,
};
use astral_llm_worker::Worker;
use serde_json::json;

async fn verify_reclaimable(run: uuid::Uuid) {
    use sqlx::Connection;
    let mut observer = sqlx::PgConnection::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let state: (String, Option<serde_json::Value>, bool, bool) = sqlx::query_as(
        "SELECT status, progress_json, retry_after IS NULL, result_json IS NULL \
         FROM llm_jobs WHERE run_id=$1 FOR UPDATE NOWAIT",
    )
    .bind(run)
    .fetch_one(&mut observer)
    .await
    .unwrap();
    assert_eq!(state, ("queued".into(), None, true, true));
}

#[tokio::test]
async fn window_rejections_reach_owner_without_generation() {
    let h = Harness::new().await;
    let (url, proxy, server, calculator) = Proxy::start(h.pool.clone(), API_KEY).await;
    let (use_case, provider) = provider::use_case(&h.pool).await;
    let worker = || {
        Worker::new(
            h.state.job_persistence.as_ref().unwrap().clone(),
            use_case.clone(),
            CalculatorClient::new(url.clone(), Some(API_KEY.into()), 120_000).unwrap(),
            MercurePublisher::from_env(),
            "p9-c2-rejections".into(),
            60,
        )
    };
    for (crash, condition, expected, status) in [
        (false, "expired", "WINDOW_EXPIRED", 410),
        (false, "purged", "WINDOW_NOT_FOUND", 404),
        (false, "changed", "WINDOW_VERSION_CHANGED", 409),
        (true, "expired", "WINDOW_EXPIRED", 410),
        (true, "changed", "WINDOW_VERSION_CHANGED", 409),
    ] {
        let mut body = h.example("natal_simplified");
        body["payload"]["request"]["input"]["precision"] = json!({
            "precision":"approximate", "time":"12:00:03", "timezone":"UTC",
            "interval":{"start":"2000-01-01T12:00:00","end":"2000-01-01T12:00:06"}
        });
        let (accepted, response) = h.submit("p9-c1-owner", SECRET_A, &unique(), &body).await;
        assert_eq!(accepted, 202, "{response}");
        let run = id(&response);
        let before = proxy.calls();
        let job_id = if crash {
            proxy.pause_next();
            let first = worker();
            let task = tokio::spawn(async move { first.tick().await });
            tokio::time::timeout(std::time::Duration::from_secs(60), proxy.wait_committed())
                .await
                .unwrap();
            assert_eq!(proxy.statuses.lock().unwrap()[before], 202);
            let job: (uuid::Uuid, Option<serde_json::Value>) =
                sqlx::query_as("SELECT job_id, progress_json FROM llm_jobs WHERE run_id=$1")
                    .bind(run)
                    .fetch_one(&h.pool)
                    .await
                    .unwrap();
            assert!(job.1.is_none());
            task.abort();
            assert!(task.await.unwrap_err().is_cancelled());
            proxy.resume();
            sqlx::query("UPDATE llm_jobs SET stale_after=clock_timestamp()-interval '1 second' WHERE run_id=$1 AND status='running'")
                .bind(run).execute(&h.pool).await.unwrap();
            assert_eq!(
                h.state
                    .job_persistence
                    .as_ref()
                    .unwrap()
                    .recover_stale_running_jobs()
                    .await
                    .unwrap(),
                1
            );
            job.0
        } else {
            assert!(worker().tick().await.unwrap());
            assert_eq!(proxy.statuses.lock().unwrap()[before], 202);
            let job: (uuid::Uuid, Option<serde_json::Value>) =
                sqlx::query_as("SELECT job_id, progress_json FROM llm_jobs WHERE run_id=$1")
                    .bind(run)
                    .fetch_one(&h.pool)
                    .await
                    .unwrap();
            assert!(job.1.is_some());
            job.0
        };
        let key =
            canonical_json_hash(&json!({"version":"calculation_job_key_v1", "job_id":job_id}));
        let key_hash = calculation_support::window_key_hash(&key);
        let changed = match condition {
            "changed" => sqlx::query("UPDATE astral_calculation_windows SET versions_json=versions_json || '{\"changed\":true}'::jsonb WHERE key_hash=$1"),
            _ => sqlx::query("UPDATE astral_calculation_windows SET touched_at=NOW()-interval '4 seconds', expires_at=NOW()-interval '3 seconds', purge_at=CASE WHEN $2 THEN NOW()-interval '1 second' ELSE NOW()+interval '1 day' END WHERE key_hash=$1"),
        };
        let result = if condition == "changed" {
            changed.bind(&key_hash).execute(&h.pool).await.unwrap()
        } else {
            changed
                .bind(&key_hash)
                .bind(condition == "purged")
                .execute(&h.pool)
                .await
                .unwrap()
        };
        assert_eq!(result.rows_affected(), 1);
        if crash {
            verify_reclaimable(run).await;
        }
        assert!(worker().tick().await.unwrap());
        assert_eq!(proxy.statuses.lock().unwrap()[before + 1], status);
        assert_eq!(proxy.calls(), before + 2);
        let (got, result) = h
            .request(
                "GET",
                &format!("/v1/jobs/{run}"),
                "p9-c1-owner",
                Some(API_KEY),
                Some(SECRET_A),
                None,
                None,
            )
            .await;
        assert_eq!(got, 200);
        assert_eq!(result["status"], "failed", "{result}");
        assert_eq!(result["error"]["code"], expected, "{result}");
        assert!(result["error"]["message"]
            .as_str()
            .unwrap()
            .contains("new request"));
        assert!(!result.to_string().contains("private-secret"));
        assert_eq!(provider.calls(), 0);
        sqlx::query("DELETE FROM astral_calculation_windows WHERE key_hash=$1")
            .bind(key_hash)
            .execute(&h.pool)
            .await
            .unwrap();
    }
    server.abort();
    calculator.abort();
}

#[tokio::test]
async fn structurally_valid_wrong_civil_identity_is_rejected_by_both_consumers() {
    use axum::{routing::post, Json, Router};
    use calculation_support::natal_identity::{fixture, IdentityCase};
    for (exact, case) in [
        (false, IdentityCase::WrongDay),
        (true, IdentityCase::WrongDay),
        (false, IdentityCase::MissingSecond),
        (false, IdentityCase::Fold),
    ] {
        let h = Harness::new().await;
        let fixture = fixture(&h.pool, exact, case).await;
        let response = fixture.response;
        let stub = Router::new().fallback(post(move || {
            let response = response.clone();
            async move { Json(response) }
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move { axum::serve(listener, stub).await.unwrap() });
        let client = CalculatorClient::new(url, None, 10_000).unwrap();
        let result = client.calculate_simplified_natal(&fixture.requested).await;
        assert_eq!(result.is_ok(), case == IdentityCase::Fold);
        server.abort();
    }
}
