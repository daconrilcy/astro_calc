use super::*;

pub(super) async fn reclaim_race(
    h: &Harness,
    run: Uuid,
    second: &Worker,
    proxy: &Proxy,
    before: &Value,
) -> Value {
    let token = before["lease_token"].as_i64().unwrap();
    expire(h, run).await;
    recover(h, run).await;
    assert!(second.tick().await.unwrap());
    let winner = snapshot(h, run).await;
    assert_eq!(winner["lease_token"].as_i64().unwrap(), token + 1);
    reserved(h, &before["lease_run_id"]).await;
    assert_eq!(proxy.calls(), 2);
    winner
}

pub(super) async fn complete_race(
    h: &Harness,
    run: Uuid,
    worker: &Worker,
    proxy: &Proxy,
    winner: &Value,
    provider: &provider::CountingProvider,
    uncertain: bool,
) {
    if uncertain {
        finish_window(h, run, worker, proxy, winner).await;
        assert_eq!(provider.calls(), 0);
    }
}

pub(super) async fn start_race(
    h: &Harness,
    proxy: &Proxy,
    first: Worker,
    code: &str,
    uncertain: bool,
) -> (
    Uuid,
    tokio::task::JoinHandle<Result<bool, sqlx::Error>>,
    Value,
) {
    let body = if uncertain {
        window(h.example(code))
    } else {
        h.example(code)
    };
    let (status, response) = h.submit("p9-t4-owner", SECRET_A, &unique(), &body).await;
    assert_eq!(status, 202, "{response}");
    let run = id(&response);
    proxy.pause_next();
    let task = tokio::spawn(async move { first.tick().await });
    timeout(Duration::from_secs(60), proxy.wait_committed())
        .await
        .unwrap();
    let before = snapshot(h, run).await;
    assert_eq!(before["status"], "running");
    let token = before["lease_token"].as_i64().unwrap();
    let first_generation = before["lease_run_id"].clone();
    assert!(token > 0 && first_generation.is_string());
    reserved(h, &first_generation).await;
    assert_eq!(
        proxy.statuses.lock().unwrap()[0],
        if uncertain { 202 } else { 200 }
    );
    (run, task, before)
}

pub(super) fn verify_angle_copy(
    provider: &provider::CountingProvider,
    code: &str,
    uncertain: bool,
) {
    if code == "natal_basic" && !uncertain {
        assert!(
            provider.angle_copies() > 0,
            "provider must copy an angle ID from the prompt"
        );
    }
}

pub(super) async fn resume_loser(
    h: &Harness,
    run: Uuid,
    proxy: &Proxy,
    task: tokio::task::JoinHandle<Result<bool, sqlx::Error>>,
    winner: &Value,
) {
    proxy.resume();
    timeout(Duration::from_secs(30), task)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(
        snapshot(h, run).await,
        *winner,
        "late worker changed winner"
    );
}
