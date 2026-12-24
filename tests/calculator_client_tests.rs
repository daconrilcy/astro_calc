use astral_llm_infra::{calculator_client::NatalCalculationReply, CalculatorClient};
use serde_json::json;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    sync::mpsc,
};

#[tokio::test]
async fn progress_is_validated_and_credentials_are_scoped() {
    let progress = json!({
        "contract_version": "calculation_progress_v1", "status": "progress",
        "cursor": 2, "total": 8, "resume": true,
        "resume_instruction": {
            "method": "POST", "path": "/v1/internal/calculations/natal", "body": "unchanged",
            "headers": ["idempotency-key", "x-window-resume-secret", "x-window-resume"],
            "resume_header_value": "true"
        }
    });
    let (url, headers) = response_stub("202 Accepted", progress.clone()).await;
    let client = CalculatorClient::new(url, None, 5_000)
        .unwrap()
        .for_job("owner", "window", "job-key", true);
    let request = json!({"request": {"input": {"precision": {"precision": "unknown"}}}});
    assert!(matches!(
        client.calculate_natal(&request).await.unwrap(),
        NatalCalculationReply::Progress {
            cursor: 2,
            total: 8
        }
    ));
    let headers = headers.await.unwrap().to_lowercase();
    assert!(headers.contains("x-window-resume-secret: window"));
    assert!(headers.contains("idempotency-key: job-key"));
    assert!(headers.contains("x-window-resume: true"));
    let (url, _) = response_stub("202 Accepted", progress.clone()).await;
    let exact = json!({"request":{"input":{"precision":{"precision":"exact"}}}});
    assert!(CalculatorClient::new(url, None, 5_000)
        .unwrap()
        .calculate_natal(&exact)
        .await
        .is_err());
    let mut invalid = progress;
    invalid["cursor"] = json!(8);
    let (url, _) = response_stub("202 Accepted", invalid).await;
    assert!(CalculatorClient::new(url, None, 5_000)
        .unwrap()
        .calculate_natal(&request)
        .await
        .is_err());
}

#[tokio::test]
async fn rejects_success_with_wrong_school_or_progress_as_200() {
    let request = json!({"request": {"selection": {"astrology_profile": "traditional", "reference_version_id": 2},
        "input": {"precision": {"precision": "exact"}}}});
    let response = json!({"response_contract_version": "astro_engine_response_v2", "facts": {
        "contract_version": "natal_facts_v1", "precision": {"state": "exact"},
        "provenance": {"astrology_profile": "modern"}, "dictionary": {"profile": {"reference_version_id": 2}}
    }});
    let (url, _) = response_stub("200 OK", response).await;
    assert!(CalculatorClient::new(url, None, 5_000)
        .unwrap()
        .calculate_natal(&request)
        .await
        .is_err());
}

#[tokio::test]
async fn exact_requests_use_owner_secret_without_resume_and_hide_upstream_errors() {
    let (url, headers) = response_stub(
        "422 Unprocessable Entity",
        json!({"error": "private-secret"}),
    )
    .await;
    let client = CalculatorClient::new(url, None, 5_000)
        .unwrap()
        .for_job("owner", "window", "job-key", true);
    let error = client
        .calculate_natal(&json!({"request": {"input": {"precision": {"precision": "exact"}}}}))
        .await
        .err()
        .unwrap();
    let headers = headers.await.unwrap().to_lowercase();
    assert!(headers.contains("x-window-resume-secret: owner"));
    assert!(headers.contains("idempotency-key: job-key"));
    assert!(!headers.contains("x-window-resume: true"));
    assert!(!format!("{:?}", error.detail()).contains("private-secret"));
}

#[tokio::test]
async fn calculator_rejections_are_terminal_and_do_not_expose_upstream_details() {
    for (status, expected) in [
        ("409 Conflict", "INVALID_INPUT"),
        ("422 Unprocessable Entity", "INVALID_INPUT"),
        ("503 Service Unavailable", "PROVIDER_UNAVAILABLE"),
    ] {
        let (url, _) = response_stub(status, json!({"error": "private-secret"})).await;
        let error = CalculatorClient::new(url, None, 5_000)
            .unwrap()
            .calculate_horoscope_daily_natal(&json!({}))
            .await
            .unwrap_err();
        assert_eq!(error.detail().code.as_str(), expected);
        assert!(!format!("{:?}", error.detail()).contains("private-secret"));
    }
}

async fn response_stub(
    status: &'static str,
    body: serde_json::Value,
) -> (String, tokio::sync::oneshot::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (sender, receiver) = tokio::sync::oneshot::channel();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut bytes = Vec::new();
        loop {
            let mut chunk = [0; 1024];
            let n = stream.read(&mut chunk).await.unwrap();
            assert!(n > 0);
            bytes.extend_from_slice(&chunk[..n]);
            if bytes.windows(4).any(|w| w == b"\r\n\r\n") {
                break;
            }
        }
        let _ = sender.send(String::from_utf8_lossy(&bytes).into_owned());
        let body = body.to_string();
        let response = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        stream.write_all(response.as_bytes()).await.unwrap();
    });
    (format!("http://{address}"), receiver)
}

#[tokio::test]
async fn calculator_client_uses_internal_calculation_paths() {
    let (base_url, mut requests) = spawn_calculator_stub(4).await;
    let client = CalculatorClient::new(base_url, Some("test-key".to_string()), 5_000)
        .expect("calculator client");

    assert!(client
        .calculate_simplified_natal(&json!({ "request": "simplified" }))
        .await
        .is_err());
    assert!(client
        .calculate_natal(&json!({ "request": "natal" }))
        .await
        .is_err());
    assert!(client
        .calculate_horoscope_daily_natal(&json!({ "request": "daily" }))
        .await
        .is_err());
    assert!(client
        .calculate_horoscope_period_natal(&json!({ "request": "period" }))
        .await
        .is_err());

    let observed = collect_requests(&mut requests, 4).await;
    assert_eq!(
        observed,
        vec![
            "POST /v1/internal/calculations/natal/simplified HTTP/1.1",
            "POST /v1/internal/calculations/natal HTTP/1.1",
            "POST /v1/internal/calculations/horoscope/daily-natal HTTP/1.1",
            "POST /v1/internal/calculations/horoscope/period/natal HTTP/1.1",
        ]
    );
}

async fn spawn_calculator_stub(expected_requests: usize) -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind calculator stub");
    let address = listener.local_addr().expect("calculator stub addr");
    let (sender, receiver) = mpsc::channel(expected_requests);

    tokio::spawn(async move {
        for _ in 0..expected_requests {
            let (mut stream, _) = listener.accept().await.expect("accept request");
            let request_line = read_request_line(&mut stream).await;
            sender.send(request_line).await.expect("record request");
            let body = r#"{"ok":true}"#;
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            stream
                .write_all(response.as_bytes())
                .await
                .expect("write response");
        }
    });

    (format!("http://{address}"), receiver)
}

async fn read_request_line(stream: &mut tokio::net::TcpStream) -> String {
    let mut buffer = Vec::new();
    loop {
        let mut chunk = [0_u8; 512];
        let read = stream.read(&mut chunk).await.expect("read request");
        assert!(read > 0, "request closed before headers");
        buffer.extend_from_slice(&chunk[..read]);
        if buffer.windows(2).any(|window| window == b"\r\n") {
            break;
        }
    }
    let headers = String::from_utf8_lossy(&buffer);
    headers.lines().next().expect("request line").to_string()
}

async fn collect_requests(receiver: &mut mpsc::Receiver<String>, expected: usize) -> Vec<String> {
    let mut observed = Vec::with_capacity(expected);
    for _ in 0..expected {
        observed.push(receiver.recv().await.expect("observed request"));
    }
    observed
}
