use std::time::Duration;

use astral_llm_domain::{provider::ReasoningEffort, SafetyMode, TokenUsageType};
use astral_llm_providers::{
    GenerationMetadata, LlmProvider, LlmProviderError, OpenAiProvider, PromptMessage, PromptRole,
    ProviderGenerationRequest,
};
use secrecy::SecretString;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    sync::oneshot,
};

fn request_with_reasoning(reasoning_effort: Option<ReasoningEffort>) -> ProviderGenerationRequest {
    ProviderGenerationRequest {
        model: "gpt-5-mini".into(),
        messages: vec![PromptMessage {
            role: PromptRole::User,
            content: "Return JSON".into(),
        }],
        structured_schema: None,
        reasoning_effort,
        temperature: Some(0.0),
        max_output_tokens: Some(128),
        safety_mode: SafetyMode::PlatformRulesOnly,
        timeout: Duration::from_secs(5),
        metadata: GenerationMetadata {
            run_id: "test-run".into(),
            request_id: None,
            product_code: "natal_prompter".into(),
            chapter_code: None,
            prompt_trace_step: None,
            prompt_trace_attempt: None,
            prompt_family: None,
            prompt_version: None,
        },
    }
}

async fn spawn_openai_stub(
    response_json: serde_json::Value,
) -> (
    String,
    oneshot::Receiver<serde_json::Value>,
    tokio::task::JoinHandle<()>,
) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind stub");
    let address = listener.local_addr().expect("stub addr");
    let (tx, rx) = oneshot::channel();
    let body = response_json.to_string();
    let handle = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("accept");
        let mut buffer = Vec::new();
        let mut header_end = None;

        loop {
            let mut chunk = [0_u8; 1024];
            let read = stream.read(&mut chunk).await.expect("read request");
            if read == 0 {
                break;
            }
            buffer.extend_from_slice(&chunk[..read]);
            if let Some(pos) = buffer.windows(4).position(|window| window == b"\r\n\r\n") {
                header_end = Some(pos + 4);
                break;
            }
        }

        let header_end = header_end.expect("request headers");
        let headers = String::from_utf8_lossy(&buffer[..header_end]);
        let content_length = headers
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                if name.eq_ignore_ascii_case("content-length") {
                    value.trim().parse::<usize>().ok()
                } else {
                    None
                }
            })
            .expect("content-length");

        while buffer.len() < header_end + content_length {
            let mut chunk = vec![0_u8; content_length];
            let read = stream.read(&mut chunk).await.expect("read body");
            if read == 0 {
                break;
            }
            buffer.extend_from_slice(&chunk[..read]);
        }

        let request_body = &buffer[header_end..header_end + content_length];
        let request_json: serde_json::Value =
            serde_json::from_slice(request_body).expect("request json");
        tx.send(request_json).expect("capture request");

        let http_response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        stream
            .write_all(http_response.as_bytes())
            .await
            .expect("write response");
    });

    (format!("http://{}", address), rx, handle)
}

#[tokio::test]
async fn openai_provider_uses_top_level_output_text() {
    let (base_url, _captured, handle) = spawn_openai_stub(serde_json::json!({
        "output_text": "{\"ok\":true}",
        "usage": { "input_tokens": 12, "output_tokens": 7 }
    }))
    .await;
    let provider = OpenAiProvider::with_base_url(SecretString::from("test-key"), base_url);

    let response = provider
        .generate(request_with_reasoning(None))
        .await
        .expect("provider response");

    assert_eq!(response.raw_text, "{\"ok\":true}");
    assert_eq!(
        response
            .parsed_json
            .as_ref()
            .and_then(|json| json.get("ok")),
        Some(&serde_json::json!(true))
    );
    let usage = response.usage.expect("usage");
    assert_eq!(usage.tokens_for(TokenUsageType::Input), Some(12));
    assert_eq!(usage.tokens_for(TokenUsageType::Output), Some(7));
    handle.await.expect("stub join");
}

#[tokio::test]
async fn openai_provider_maps_input_output_cache_and_reasoning_usage() {
    let (base_url, _captured, handle) = spawn_openai_stub(serde_json::json!({
        "output_text": "{\"ok\":true}",
        "usage": {
            "input_tokens": 100,
            "input_tokens_details": { "cached_tokens": 25 },
            "output_tokens": 40,
            "output_tokens_details": { "reasoning_tokens": 9 }
        }
    }))
    .await;
    let provider = OpenAiProvider::with_base_url(SecretString::from("test-key"), base_url);

    let response = provider
        .generate(request_with_reasoning(None))
        .await
        .expect("provider response");

    let usage = response.usage.expect("usage");
    assert_eq!(usage.tokens_for(TokenUsageType::Input), Some(100));
    assert_eq!(usage.tokens_for(TokenUsageType::Output), Some(40));
    assert_eq!(usage.tokens_for(TokenUsageType::Cache), Some(25));
    assert_eq!(usage.tokens_for(TokenUsageType::Reasoning), Some(9));
    assert!(usage.items.iter().any(|item| {
        item.usage_type == TokenUsageType::Cache
            && item.usage_subtype.as_deref() == Some("read")
            && item.provider_metric_name.as_deref() == Some("input_tokens_details.cached_tokens")
    }));
    assert!(usage.items.iter().any(|item| {
        item.usage_type == TokenUsageType::Reasoning
            && item.provider_metric_name.as_deref()
                == Some("output_tokens_details.reasoning_tokens")
    }));
    handle.await.expect("stub join");
}

#[tokio::test]
async fn openai_provider_falls_back_to_output_messages() {
    let (base_url, _captured, handle) = spawn_openai_stub(serde_json::json!({
        "output": [
            { "type": "reasoning", "id": "r1" },
            {
                "type": "message",
                "role": "assistant",
                "content": [
                    { "type": "output_text", "text": "{\"chapter\":\"identity\"}" }
                ]
            }
        ]
    }))
    .await;
    let provider = OpenAiProvider::with_base_url(SecretString::from("test-key"), base_url);

    let response = provider
        .generate(request_with_reasoning(None))
        .await
        .expect("provider response");

    assert_eq!(response.raw_text, "{\"chapter\":\"identity\"}");
    assert_eq!(
        response
            .parsed_json
            .as_ref()
            .and_then(|json| json.get("chapter"))
            .and_then(|value| value.as_str()),
        Some("identity")
    );
    handle.await.expect("stub join");
}

#[tokio::test]
async fn openai_provider_reports_reasoning_only_responses() {
    let (base_url, _captured, handle) = spawn_openai_stub(serde_json::json!({
        "status": "completed",
        "output": [{ "type": "reasoning", "id": "r1" }]
    }))
    .await;
    let provider = OpenAiProvider::with_base_url(SecretString::from("test-key"), base_url);

    let error = provider
        .generate(request_with_reasoning(None))
        .await
        .expect_err("reasoning only should fail");

    assert!(matches!(error, LlmProviderError::InvalidResponse(_)));
    assert!(error.to_string().contains("reasoning only"));
    handle.await.expect("stub join");
}

#[tokio::test]
async fn openai_provider_downgrades_none_reasoning_effort_to_minimal() {
    let (base_url, captured, handle) = spawn_openai_stub(serde_json::json!({
        "output_text": "{\"ok\":true}"
    }))
    .await;
    let provider = OpenAiProvider::with_base_url(SecretString::from("test-key"), base_url);

    provider
        .generate(request_with_reasoning(Some(ReasoningEffort::None)))
        .await
        .expect("provider response");

    let request_json = captured.await.expect("captured request");
    assert_eq!(
        request_json
            .get("reasoning")
            .and_then(|value| value.get("effort"))
            .and_then(|value| value.as_str()),
        Some("minimal")
    );
    handle.await.expect("stub join");
}

#[path = "support/provider_protocol.rs"]
mod protocol;

#[tokio::test]
async fn openai_router_captures_wire_contract_and_retry() {
    use astral_llm_domain::provider::ProviderKind;
    use serde_json::json;
    use std::sync::Arc;

    let response = json!({"output_text":"{\"answer\":\"yes\"}"});
    let (url, task) = protocol::stub(vec![
        protocol::Reply {
            status: "429 Too Many Requests",
            location: None,
            body: json!({}),
        },
        protocol::success(response),
    ])
    .await;
    let router = protocol::router(
        Arc::new(OpenAiProvider::with_base_url(
            SecretString::from("test-key"),
            url,
        )),
        1,
    );
    let mut request = protocol::request(
        ProviderKind::OpenAi,
        "gpt-4o-mini",
        SafetyMode::PlatformRulesOnly,
    );
    request.reasoning_effort = None;
    let result = protocol::generate(&router, request, ProviderKind::OpenAi)
        .await
        .expect("route");
    assert!(!result.fallback_used);
    assert_eq!(result.response.parsed_json, Some(json!({"answer":"yes"})));
    let captures = task.await.expect("stub");
    assert_eq!(captures.len(), 2, "one router retry, two network requests");
    for capture in &captures {
        assert_eq!(capture.request_line, "POST /v1/responses HTTP/1.1");
        assert!(capture
            .headers
            .to_ascii_lowercase()
            .contains("authorization: bearer test-key"));
        assert_eq!(
            capture.body,
            json!({
                "model":"gpt-4o-mini", "store":false, "temperature":0.5, "max_output_tokens":128,
                "input":[
                    {"role":"developer","content":[{"type":"input_text","text":"system"}]},
                    {"role":"developer","content":[{"type":"input_text","text":"developer"}]},
                    {"role":"user","content":[{"type":"input_text","text":"question"}]},
                    {"role":"assistant","content":[{"type":"input_text","text":"previous"}]},
                    {"role":"user","content":[{"type":"input_text","text":"continue"}]}
                ],
                "text":{"format":{"type":"json_schema","name":"structured_reading","strict":true,
                    "schema":{"type":"object","properties":{"answer":{"type":"string"}},"required":["answer"],"additionalProperties":false}}}
            })
        );
    }
}

#[tokio::test]
async fn openai_router_records_cross_origin_redirect() {
    use astral_llm_domain::provider::ProviderKind;
    use serde_json::json;
    use std::sync::Arc;

    let (destination, destination_task) =
        protocol::stub(vec![protocol::success(json!({"output_text":"ok"}))]).await;
    let (origin, origin_task) = protocol::stub(vec![protocol::Reply {
        status: "307 Temporary Redirect",
        location: Some(format!("{destination}/redirected")),
        body: json!({}),
    }])
    .await;
    let router = protocol::router(
        Arc::new(OpenAiProvider::with_base_url(
            SecretString::from("test-key"),
            origin,
        )),
        0,
    );
    let request = protocol::request(
        ProviderKind::OpenAi,
        "gpt-4o-mini",
        SafetyMode::PlatformRulesOnly,
    );
    let result = protocol::generate(&router, request, ProviderKind::OpenAi)
        .await
        .expect("reference follows redirect");
    assert!(!result.fallback_used);
    assert_eq!(origin_task.await.expect("origin").len(), 1);
    let redirected = destination_task.await.expect("destination");
    assert_eq!(
        redirected.len(),
        1,
        "reference performs two network requests for one router attempt"
    );
    assert_eq!(redirected[0].request_line, "POST /redirected HTTP/1.1");
    assert!(!redirected[0]
        .headers
        .to_ascii_lowercase()
        .contains("authorization:"));
}
