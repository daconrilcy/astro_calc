use std::time::Duration;

use astral_llm_infra::{CalculatorClient, MercurePublisher};
use astral_llm_worker::Worker;
use serde_json::{json, Value};
use tokio::time::timeout;
use uuid::Uuid;

use super::{
    harness::{id, unique, Harness, API_KEY, SECRET_A, SECRET_B},
    notifications::{control, hub, until_control},
    provider,
    proxy::Proxy,
};

fn window(mut body: Value) -> Value {
    body["payload"]["request"]["input"]["precision"] = json!({
        "precision":"approximate", "time":"12:00:03", "timezone":"UTC",
        "interval":{"start":"2000-01-01T12:00:00","end":"2000-01-01T12:00:06"}
    });
    body
}

async fn snapshot(h: &Harness, run: Uuid) -> Value {
    sqlx::query_scalar("SELECT to_jsonb(j) FROM llm_jobs j WHERE run_id=$1")
        .bind(run)
        .fetch_one(&h.pool)
        .await
        .unwrap()
}

async fn expire(h: &Harness, run: Uuid) {
    let updated = sqlx::query(
        "UPDATE llm_jobs SET stale_after=clock_timestamp()-interval '1 second' WHERE run_id=$1 AND status='running'"
    ).bind(run).execute(&h.pool).await.unwrap();
    assert_eq!(updated.rows_affected(), 1);
}

async fn recover(h: &Harness, run: Uuid) {
    let jobs = h.state.job_persistence.as_ref().unwrap();
    assert_eq!(jobs.recover_stale_running_jobs().await.unwrap(), 1);
    sqlx::query("UPDATE llm_jobs SET retry_after=NULL WHERE run_id=$1 AND status='queued'")
        .bind(run)
        .execute(&h.pool)
        .await
        .unwrap();
}

async fn reserved(h: &Harness, generation: &Value) {
    let generation = Uuid::parse_str(generation.as_str().unwrap()).unwrap();
    let present: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM llm_protected_run_ids WHERE run_id=$1)")
            .bind(generation)
            .fetch_one(&h.pool)
            .await
            .unwrap();
    assert!(present);
}

async fn owner_status(h: &Harness, run: Uuid) -> Value {
    let (status, body) = h
        .request(
            "GET",
            &format!("/v1/jobs/{run}"),
            "p9-t4-owner",
            Some(API_KEY),
            Some(SECRET_A),
            None,
            None,
        )
        .await;
    assert_eq!(status, 200);
    body
}

async fn start_notifications() -> (reqwest::Client, reqwest::Response) {
    let hub_url = hub();
    assert_eq!(std::env::var("ASTRAL_LLM_MERCURE_URL").unwrap(), hub_url);
    let http = reqwest::Client::new();
    let mut stream = timeout(
        Duration::from_secs(10),
        http.get(hub_url)
            .query(&[("topic", "*")])
            .header("accept", "text/event-stream")
            .send(),
    )
    .await
    .unwrap()
    .unwrap()
    .error_for_status()
    .unwrap();
    let first_control = unique();
    control(&http, &first_control).await;
    until_control(&mut stream, &first_control, &[]).await;
    (http, stream)
}

async fn require_empty_queue(h: &Harness) {
    let queued: i64 =
        sqlx::query_scalar("SELECT count(*) FROM llm_jobs WHERE status IN ('queued','running')")
            .fetch_one(&h.pool)
            .await
            .unwrap();
    assert_eq!(queued, 0, "V13c needs an isolated empty worker queue");
}

async fn race(code: &str, uncertain: bool) {
    let h = Harness::new().await;
    require_empty_queue(&h).await;
    let (http, mut stream) = start_notifications().await;

    let (url, proxy, server, calculator) = Proxy::start(h.pool.clone(), API_KEY).await;
    let (use_case, provider) = provider::use_case(&h.pool).await;
    let jobs = h.state.job_persistence.as_ref().unwrap().clone();
    let worker = |name: &str| {
        Worker::new(
            jobs.clone(),
            use_case.clone(),
            CalculatorClient::new(url.clone(), Some(API_KEY.into()), 120_000).unwrap(),
            MercurePublisher::from_env(),
            name.into(),
            60,
        )
    };
    let first = worker("p9-t4-first");
    let second = worker("p9-t4-second");
    let (run, task, before) = start_race(&h, &proxy, first, code, uncertain).await;
    let winner = reclaim_race(&h, run, &second, &proxy, &before).await;
    verify_winner(&h, run, &before, &winner, uncertain, provider.calls()).await;
    verify_angle_copy(&provider, code, uncertain);
    let calls = provider.calls();
    resume_loser(&h, run, &proxy, task, &winner).await;
    assert_eq!(provider.calls(), calls, "late worker invoked provider");
    complete_race(&h, run, &second, &proxy, &winner, &provider, uncertain).await;
    verify_final(&h, run, &second, code, uncertain).await;
    let last = unique();
    control(&http, &last).await;
    until_control(
        &mut stream,
        &last,
        &[&run.to_string(), "p9-t4-owner", "completed"],
    )
    .await;
    assert!(proxy.calls() >= 2);
    server.abort();
    calculator.abort();
}

mod race_phases;
use race_phases::{complete_race, reclaim_race, resume_loser, start_race, verify_angle_copy};

async fn verify_final(h: &Harness, run: Uuid, worker: &Worker, code: &str, uncertain: bool) {
    let (status, result) = h
        .request(
            "GET",
            &format!("/v1/jobs/{run}"),
            "p9-t4-owner",
            Some(API_KEY),
            Some(SECRET_A),
            None,
            None,
        )
        .await;
    assert_eq!(status, 200);
    assert_eq!(result["status"], "completed");
    assert!(result.get("progress").is_none());
    if !uncertain {
        assert_eq!(result["result"]["reading_status"], "available");
        assert_eq!(result["result"]["reading"]["status"], "success");
        if code == "natal_basic" {
            linked_horoscope(h, worker, &result).await;
        }
    }
}

async fn verify_winner(
    h: &Harness,
    run: Uuid,
    before: &Value,
    winner: &Value,
    uncertain: bool,
    calls: usize,
) {
    if !uncertain {
        assert_eq!(winner["status"], "completed", "{winner}");
        assert!(calls > 0);
        return;
    }
    assert_eq!(winner["status"], "queued");
    assert!(winner["progress_json"]["cursor"].as_i64().unwrap() > 0);
    assert!(winner["result_json"].is_null());
    assert_eq!(winner["attempt_count"], before["attempt_count"]);
    assert_eq!(calls, 0);
    let visible = owner_status(h, run).await;
    assert_eq!(visible["progress"], winner["progress_json"]);
    assert!(visible.get("result").is_none());
}

async fn finish_window(h: &Harness, run: Uuid, worker: &Worker, proxy: &Proxy, winner: &Value) {
    let mut cursor = winner["progress_json"]["cursor"].as_i64().unwrap();
    let total = winner["progress_json"]["total"].as_i64().unwrap();
    let mut token = winner["lease_token"].as_i64().unwrap();
    for _ in 0..12 {
        if snapshot(h, run).await["status"] == "completed" {
            break;
        }
        let calls_before = proxy.calls();
        assert!(worker.tick().await.unwrap());
        assert_eq!(proxy.calls(), calls_before + 1);
        let current = snapshot(h, run).await;
        assert_eq!(current["lease_token"].as_i64().unwrap(), token + 1);
        token += 1;
        cursor = verify_window_step(&current, cursor, total);
    }
    let terminal = snapshot(h, run).await;
    assert_eq!(terminal["status"], "completed", "{terminal}");
    assert!(terminal["progress_json"].is_null());
    assert_eq!(terminal["result_json"]["reading_status"], "unavailable");
    assert!(terminal["result_json"]["reading"].is_null());
}

fn verify_window_step(current: &Value, cursor: i64, total: i64) -> i64 {
    if current["status"] != "queued" {
        return cursor;
    }
    let next = current["progress_json"]["cursor"].as_i64().unwrap();
    assert!(next > cursor);
    assert_eq!(current["progress_json"]["total"].as_i64().unwrap(), total);
    next
}

async fn linked_horoscope(h: &Harness, worker: &Worker, natal: &Value) {
    let chart = natal["result"]["calculation"]["calculation_result"]["chart_calculation_id"]
        .as_i64()
        .expect("exact natal chart id");
    let mut body = h.example("horoscope_free_daily");
    body["payload"]["chart_calculation_id"] = json!(chart.to_string());
    for (secret, authorized) in [(SECRET_A, true), (SECRET_B, false)] {
        let (status, response) = h.submit("p9-t4-owner", secret, &unique(), &body).await;
        assert_eq!(status, 202, "{response}");
        let run = id(&response);
        assert!(worker.tick().await.unwrap());
        let row = snapshot(h, run).await;
        assert_eq!(
            row["status"],
            if authorized { "completed" } else { "failed" },
            "{row}"
        );
        if !authorized {
            assert!(row["result_json"].is_null());
        }
    }
}

#[tokio::test]
async fn window_races_resume_without_generation() {
    for code in ["natal_basic", "natal_simplified"] {
        race(code, true).await;
    }
}

#[tokio::test]
async fn exact_race_has_one_generation_and_no_late_write() {
    race("natal_basic", false).await;
}

#[tokio::test]
async fn exact_race_simplified_has_one_generation_and_no_late_write() {
    race("natal_simplified", false).await;
}

#[tokio::test]
async fn calculator_failure_is_terminal_without_generation() {
    let h = Harness::new().await;
    let (url, proxy, server, calculator) = Proxy::start(h.pool.clone(), API_KEY).await;
    let (use_case, provider) = provider::use_case(&h.pool).await;
    let worker = Worker::new(
        h.state.job_persistence.as_ref().unwrap().clone(),
        use_case,
        CalculatorClient::new(url, Some(API_KEY.into()), 120_000).unwrap(),
        MercurePublisher::from_env(),
        "p9-t4-error".into(),
        60,
    );
    let (status, response) = h
        .submit(
            "p9-t4-error",
            SECRET_A,
            &unique(),
            &h.example("natal_simplified"),
        )
        .await;
    assert_eq!(status, 202);
    let run = id(&response);
    proxy.fail_next();
    assert!(worker.tick().await.unwrap());
    let row = snapshot(&h, run).await;
    assert_eq!(row["status"], "failed", "{row}");
    assert!(!row["error_json"].is_null());
    assert!(row["result_json"].is_null());
    assert_eq!(proxy.calls(), 1);
    assert_eq!(provider.calls(), 0);
    let (status, result) = h
        .request(
            "GET",
            &format!("/v1/jobs/{run}"),
            "p9-t4-error",
            Some(API_KEY),
            Some(SECRET_A),
            None,
            None,
        )
        .await;
    assert_eq!(status, 200);
    assert_eq!(result["status"], "failed");
    assert!(result.get("error").is_some());
    server.abort();
    calculator.abort();
    h.cancel_owned().await;
}

#[tokio::test]
async fn heartbeat_extends_live_lease_while_calculator_response_is_blocked() {
    let h = Harness::new().await;
    let (url, proxy, server, calculator) = Proxy::start(h.pool.clone(), API_KEY).await;
    let (use_case, provider) = provider::use_case(&h.pool).await;
    let worker = Worker::new(
        h.state.job_persistence.as_ref().unwrap().clone(),
        use_case,
        CalculatorClient::new(url, Some(API_KEY.into()), 120_000).unwrap(),
        MercurePublisher::from_env(),
        "p9-t4-heartbeat".into(),
        3,
    );
    let (status, response) = h
        .submit(
            "p9-t4-owner",
            SECRET_A,
            &unique(),
            &window(h.example("natal_simplified")),
        )
        .await;
    assert_eq!(status, 202);
    let run = id(&response);
    proxy.pause_next();
    let task = tokio::spawn(async move { worker.tick().await });
    timeout(Duration::from_secs(30), proxy.wait_committed())
        .await
        .unwrap();
    let initial = snapshot(&h, run).await;
    let deadline = initial["stale_after"].as_str().unwrap();
    timeout(Duration::from_secs(5), async {
        loop {
            let extended: bool = sqlx::query_scalar(
                "SELECT stale_after > $2::timestamptz AND stale_after > clock_timestamp()
                 FROM llm_jobs WHERE run_id=$1 AND status='running'",
            )
            .bind(run)
            .bind(deadline)
            .fetch_one(&h.pool)
            .await
            .unwrap();
            if extended {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("heartbeat did not renew the live lease");
    let renewed = snapshot(&h, run).await;
    assert_eq!(initial["lease_token"], renewed["lease_token"]);
    assert_eq!(initial["lease_run_id"], renewed["lease_run_id"]);
    proxy.resume();
    assert!(timeout(Duration::from_secs(15), task)
        .await
        .unwrap()
        .unwrap()
        .unwrap());
    let queued = snapshot(&h, run).await;
    assert_eq!(queued["status"], "queued");
    assert!(queued["progress_json"]["cursor"].as_i64().unwrap() > 0);
    assert_eq!(proxy.calls(), 1);
    assert_eq!(provider.calls(), 0);
    h.cancel_owned().await;
    server.abort();
    calculator.abort();
}

#[tokio::test]
async fn retry_keeps_confirmed_progress_and_total() {
    let h = Harness::new().await;
    let (url, proxy, server, calculator) = Proxy::start(h.pool.clone(), API_KEY).await;
    let (use_case, provider) = provider::use_case(&h.pool).await;
    let jobs = h.state.job_persistence.as_ref().unwrap().clone();
    let worker = Worker::new(
        jobs.clone(),
        use_case,
        CalculatorClient::new(url, Some(API_KEY.into()), 120_000).unwrap(),
        MercurePublisher::from_env(),
        "p9-t4-retry".into(),
        60,
    );
    let (status, response) = h
        .submit(
            "p9-t4-owner",
            SECRET_A,
            &unique(),
            &window(h.example("natal_basic")),
        )
        .await;
    assert_eq!(status, 202);
    let run = id(&response);
    assert!(worker.tick().await.unwrap());
    let confirmed = snapshot(&h, run).await;
    let job = jobs
        .claim_next_queued_job("retry-fault", 60)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.run_id, run);
    assert!(jobs
        .mark_failed(&job, &json!({"code":"recette"}), true)
        .await
        .unwrap());
    let retried = snapshot(&h, run).await;
    assert_eq!(retried["status"], "queued");
    assert_eq!(retried["progress_json"], confirmed["progress_json"]);
    sqlx::query("UPDATE llm_jobs SET retry_after=NULL WHERE run_id=$1")
        .bind(run)
        .execute(&h.pool)
        .await
        .unwrap();
    assert!(worker.tick().await.unwrap());
    let advanced = snapshot(&h, run).await;
    assert_eq!(
        advanced["progress_json"]["total"],
        confirmed["progress_json"]["total"]
    );
    assert!(
        advanced["progress_json"]["cursor"].as_i64().unwrap()
            > confirmed["progress_json"]["cursor"].as_i64().unwrap()
    );
    assert_eq!(proxy.calls(), 2);
    assert_eq!(provider.calls(), 0);
    h.cancel_owned().await;
    server.abort();
    calculator.abort();
}

#[tokio::test]
async fn lease_expiring_while_waiting_for_row_lock_rejects_mutation() {
    let h = Harness::new().await;
    let (status, response) = h
        .submit(
            "p9-t4-lock",
            SECRET_A,
            &unique(),
            &h.example("natal_simplified"),
        )
        .await;
    assert_eq!(status, 202);
    let run = id(&response);
    let jobs = h.state.job_persistence.as_ref().unwrap().clone();
    let job = jobs
        .claim_next_queued_job("lock-owner", 60)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.run_id, run);
    let mut tx = h.pool.begin().await.unwrap();
    sqlx::query("UPDATE llm_jobs SET stale_after=clock_timestamp()+interval '200 milliseconds' WHERE run_id=$1")
        .bind(run).execute(&mut *tx).await.unwrap();
    let writer_jobs = jobs.clone();
    let writer_job = job.clone();
    let writer = tokio::spawn(async move {
        writer_jobs
            .mark_progress(&writer_job, &json!({"cursor":1,"total":2}))
            .await
    });
    timeout(Duration::from_secs(5), async {
        loop {
            let waiting: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND application_name=current_setting('application_name') AND wait_event_type='Lock' AND query LIKE '%llm_jobs%')"
            ).fetch_one(&h.pool).await.unwrap();
            if waiting { break; }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.unwrap();
    sqlx::query("SELECT pg_sleep(0.3)")
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert!(!writer.await.unwrap().unwrap());
    assert!(!jobs.touch_heartbeat(&job, 60).await.unwrap());
    assert!(!jobs.mark_completed(&job, &json!({}), None).await.unwrap());
    assert!(!jobs
        .mark_failed(&job, &json!({"code":"late"}), false)
        .await
        .unwrap());
    assert!(!jobs
        .mark_safety_rejected(&job, &json!({"code":"late"}))
        .await
        .unwrap());
    assert!(snapshot(&h, run).await["progress_json"].is_null());
    recover(&h, run).await;
    sqlx::query("UPDATE llm_jobs SET status='cancelled', completed_at=NOW() WHERE run_id=$1 AND status='queued'")
        .bind(run).execute(&h.pool).await.unwrap();
}

#[tokio::test]
async fn cancelled_mutation_does_not_poison_pool() {
    use sqlx::Connection;
    let h = Harness::new().await;
    require_empty_queue(&h).await;
    let (status, response) = h
        .submit(
            "p9-t4-cancel",
            SECRET_A,
            &unique(),
            &h.example("natal_simplified"),
        )
        .await;
    assert_eq!(status, 202);
    let run = id(&response);
    let jobs = h.state.job_persistence.as_ref().unwrap().clone();
    let job = jobs
        .claim_next_queued_job("cancel-owner", 60)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.run_id, run);
    let mut observer = h.observer().await;
    let mut blocker = observer.begin().await.unwrap();
    sqlx::query("SELECT job_id FROM llm_jobs WHERE run_id=$1 FOR UPDATE")
        .bind(run)
        .execute(&mut *blocker)
        .await
        .unwrap();
    let writer_jobs = jobs.clone();
    let writer_job = job.clone();
    let writer = tokio::spawn(async move {
        writer_jobs
            .mark_progress(&writer_job, &json!({"cursor":1,"total":2}))
            .await
    });
    timeout(Duration::from_secs(5), async {
        loop {
            let waiting: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND application_name=current_setting('application_name') AND wait_event_type='Lock' AND query LIKE '%llm_jobs%')"
            ).fetch_one(&h.pool).await.unwrap();
            if waiting { break; }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.unwrap();
    writer.abort();
    assert!(writer.await.unwrap_err().is_cancelled());
    blocker.commit().await.unwrap();
    let progress: Option<Value> =
        sqlx::query_scalar("SELECT progress_json FROM llm_jobs WHERE run_id=$1 FOR UPDATE NOWAIT")
            .bind(run)
            .fetch_one(&mut observer)
            .await
            .unwrap();
    assert!(progress.is_none());
    assert!(jobs.touch_heartbeat(&job, 60).await.unwrap());
    assert!(jobs
        .mark_failed(&job, &json!({"code":"test"}), false)
        .await
        .unwrap());
}
