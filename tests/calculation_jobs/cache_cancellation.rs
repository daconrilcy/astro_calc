use std::{
    future::Future,
    task::{Context, Poll, Waker},
    time::Duration,
};

use astral_llm_api::{auth::require_api_key, routes};
use astral_llm_infra::{
    JobPersistence, NatalExplanationCacheKey, NatalExplanationCacheRecord, RunPersistence,
};
use axum::middleware;
use sqlx::{postgres::PgPoolOptions, Connection, PgConnection};
use tokio::time::{sleep, timeout};

use super::harness::{id, unique, Harness, SECRET_A};

fn record(hash: &str, explanation: &str) -> NatalExplanationCacheRecord {
    NatalExplanationCacheRecord {
        language_code: "fr".into(),
        kind_code: "placement".into(),
        key_hash: hash.into(),
        key_json: serde_json::json!({"type":"placement", "nonce":hash}),
        title: "Test".into(),
        explanation: explanation.into(),
        expression_primary: None,
        provider: "fake".into(),
        model: "test".into(),
        prompt_version: "test-v1".into(),
    }
}

async fn observe_begin(observer: &mut PgConnection, pid: i32) {
    timeout(Duration::from_secs(5), async {
        loop {
            let beginning: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE pid=$1 \
                 AND state='idle in transaction' AND query='BEGIN')",
            )
            .bind(pid)
            .fetch_one(&mut *observer)
            .await
            .unwrap();
            if beginning {
                break;
            }
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("cache BEGIN was not observed on the shared backend");
}

#[tokio::test]
async fn cache_begin_cancellation_cannot_poison_job_pool() {
    let mut h = Harness::new().await;
    let url = std::env::var("DATABASE_URL").unwrap();
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .test_before_acquire(false)
        .connect(&url)
        .await
        .unwrap();
    let mut observer = PgConnection::connect(&url).await.unwrap();
    let jobs = std::sync::Arc::new(JobPersistence::new(pool.clone()));
    let cache = RunPersistence::new(pool.clone());
    h.state.job_persistence = Some(jobs.clone());
    h.state.persistence = Some(std::sync::Arc::new(RunPersistence::new(pool.clone())));
    h.app = routes::router(h.state.clone()).layer(middleware::from_fn_with_state(
        h.state.clone(),
        require_api_key,
    ));

    let idempotency = unique();
    let (status, response) = h
        .submit(
            "p9-c4-owner",
            SECRET_A,
            &idempotency,
            &h.example("natal_basic"),
        )
        .await;
    assert_eq!(status, 202, "{response}");
    let run = id(&response);
    let job = jobs
        .claim_next_queued_job("cache-cancel", 60)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.run_id, run);
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&pool)
        .await
        .unwrap();
    timeout(Duration::from_secs(5), async {
        while pool.num_idle() != 1 {
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();

    let hash = unique();
    let records = [record(&hash, "interrupted")];
    let mut future = Box::pin(cache.upsert_natal_explanations(&records));
    let mut context = Context::from_waker(Waker::noop());
    assert!(matches!(future.as_mut().poll(&mut context), Poll::Pending));
    observe_begin(&mut observer, pid).await;
    drop(future);

    let replacement: i32 = timeout(
        Duration::from_secs(5),
        sqlx::query_scalar("SELECT pg_backend_pid()").fetch_one(&pool),
    )
    .await
    .unwrap()
    .unwrap();
    assert_ne!(
        replacement, pid,
        "interrupted transaction must discard its backend"
    );
    let absent: bool = sqlx::query_scalar(
        "SELECT NOT EXISTS(SELECT 1 FROM pg_stat_activity WHERE pid=$1 AND xact_start IS NOT NULL)",
    )
    .bind(pid)
    .fetch_one(&mut observer)
    .await
    .unwrap();
    assert!(absent);
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM llm_natal_explanation_facts WHERE key_hash=$1")
            .bind(&hash)
            .fetch_one(&mut observer)
            .await
            .unwrap();
    assert_eq!(count, 0);

    sqlx::query("UPDATE llm_jobs SET stale_after=clock_timestamp()-interval '1 second' WHERE run_id=$1 AND status='running'")
        .bind(run).execute(&mut observer).await.unwrap();
    assert_eq!(jobs.recover_stale_running_jobs().await.unwrap(), 1);
    let state: (String, bool, bool) = sqlx::query_as("SELECT status, progress_json IS NULL, retry_after IS NULL FROM llm_jobs WHERE run_id=$1 FOR UPDATE NOWAIT")
        .bind(run).fetch_one(&mut observer).await.unwrap();
    assert_eq!(state, ("queued".into(), true, true));
    let resumed = jobs
        .claim_next_queued_job("cache-resume", 60)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(resumed.run_id, run);
    assert_eq!(resumed.lease_token, job.lease_token + 1);
    assert!(jobs
        .mark_failed(&resumed, &serde_json::json!({"code":"test"}), false)
        .await
        .unwrap());
    assert!(jobs
        .claim_next_queued_job("cache-extra", 60)
        .await
        .unwrap()
        .is_none());
    let status: String = sqlx::query_scalar("SELECT status FROM llm_jobs WHERE run_id=$1")
        .bind(run)
        .fetch_one(&mut observer)
        .await
        .unwrap();
    assert_eq!(status, "failed");

    let (conflict, response) = h
        .submit(
            "p9-c4-owner",
            SECRET_A,
            &idempotency,
            &h.example("natal_simplified"),
        )
        .await;
    assert_eq!(conflict, 409, "{response}");
    assert_eq!(response["error"]["code"], "IDEMPOTENCY_CONFLICT");

    cache
        .upsert_natal_explanations(&[record(&hash, "first")])
        .await
        .unwrap();
    cache
        .upsert_natal_explanations(&[record(&hash, "updated")])
        .await
        .unwrap();
    let found = cache
        .lookup_natal_explanations(&[NatalExplanationCacheKey {
            language_code: "fr".into(),
            key_hash: hash,
        }])
        .await
        .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].explanation, "updated");
    assert!(cache.get_run_audit(run).await.unwrap().is_none());
    assert!(cache
        .get_run_audit(uuid::Uuid::new_v4())
        .await
        .unwrap()
        .is_none());
    let reused: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        reused, replacement,
        "completed transactions should reuse the healthy backend"
    );
}
