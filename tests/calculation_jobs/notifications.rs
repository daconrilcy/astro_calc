use super::harness::{id, unique, Harness, API_KEY, SECRET_A};
use astral_llm_infra::MercurePublisher;
use reqwest::Response;
use std::time::Duration;
use tokio::time::timeout;

pub(super) fn hub() -> String {
    let url = std::env::var("ASTRAL_LLM_MERCURE_URL").expect("recipe Mercure URL required");
    let parsed = reqwest::Url::parse(&url).unwrap();
    assert_eq!(parsed.scheme(), "http");
    assert!(matches!(
        parsed.host_str(),
        Some("127.0.0.1" | "localhost" | "mercure")
    ));
    assert_eq!(parsed.path(), "/.well-known/mercure");
    url
}

pub(super) async fn control(client: &reqwest::Client, marker: &str) {
    let jwt = std::env::var("ASTRAL_LLM_MERCURE_PUBLISHER_JWT").expect("recette JWT required");
    let response = client
        .post(hub())
        .bearer_auth(jwt)
        .header("content-type", "application/x-www-form-urlencoded")
        .body(format!("topic=p9-t3-control&data={marker}"))
        .send()
        .await
        .unwrap();
    assert!(
        response.status().is_success(),
        "control publish: {}",
        response.status()
    );
}

pub(super) async fn until_control(stream: &mut Response, marker: &str, forbidden: &[&str]) {
    timeout(Duration::from_secs(10), async {
        let mut received = String::new();
        loop {
            let chunk = stream.chunk().await.unwrap().expect("SSE stream closed");
            received.push_str(&String::from_utf8_lossy(&chunk));
            for value in forbidden {
                assert!(!received.contains(value), "private event on anonymous SSE");
            }
            if received.contains(marker) {
                break;
            }
        }
    })
    .await
    .expect("SSE control not received");
}

#[tokio::test]
async fn anonymous_subscriber_never_receives_protected_outcomes() {
    let h = Harness::new().await;
    let client = reqwest::Client::new();
    let mut stream = timeout(
        Duration::from_secs(10),
        client
            .get(hub())
            .query(&[("topic", "*")])
            .header("accept", "text/event-stream")
            .send(),
    )
    .await
    .unwrap()
    .unwrap()
    .error_for_status()
    .unwrap();
    let first = unique();
    control(&client, &first).await;
    until_control(&mut stream, &first, &[]).await;
    let publisher = MercurePublisher::from_env();
    let mut legacy = h
        .catalog
        .integration_services
        .values()
        .find(|service| service.service_code.ends_with("_from_payload"))
        .expect("legacy control service")
        .clone();
    legacy.supports_mercure = true;
    let control_run = unique();
    assert!(
        publisher
            .publish_job_status(&legacy, "control", &control_run, "control")
            .await
    );
    until_control(&mut stream, &control_run, &[]).await;
    let service = h
        .state
        .use_case
        .catalog()
        .integration_service("natal_simplified")
        .unwrap();
    let mut mistaken_service = service.clone();
    mistaken_service.supports_mercure = true;
    let body = h.example("natal_simplified");
    let mut runs = Vec::new();
    for (success, status) in [(true, "completed"), (false, "failed")] {
        let (http, response) = h.submit("private-tenant", SECRET_A, &unique(), &body).await;
        assert_eq!(http, 202, "{response}");
        let run = id(&response);
        runs.push(run.to_string());
        h.terminal(run, success).await;
        assert!(
            !publisher
                .publish_job_status(service, "private-tenant", &run.to_string(), status)
                .await
        );
        assert!(
            !publisher
                .publish_job_status(
                    &mistaken_service,
                    "private-tenant",
                    &run.to_string(),
                    status
                )
                .await
        );
        let path = format!("/v1/jobs/{run}");
        let (http, result) = h
            .request(
                "GET",
                &path,
                "private-tenant",
                Some(API_KEY),
                Some(SECRET_A),
                None,
                None,
            )
            .await;
        assert_eq!(http, 200);
        assert_eq!(result["status"], status);
        assert!(result
            .get(if success { "result" } else { "error" })
            .is_some());
    }
    let last = unique();
    control(&client, &last).await;
    let mut forbidden: Vec<&str> = runs.iter().map(String::as_str).collect();
    forbidden.extend([
        "private-tenant",
        "completed",
        "failed",
        "resultat-confidentiel",
        "erreur-confidentielle",
    ]);
    until_control(&mut stream, &last, &forbidden).await;
    h.cancel_owned().await;
}
