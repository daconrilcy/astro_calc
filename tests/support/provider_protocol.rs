use std::{sync::Arc, time::Duration};

use astral_llm_application::{
    build_provider_map, ModelCapabilityRegistry, ProviderCircuitBreaker, ProviderRouter,
    ProviderSchemaCompiler,
};
use astral_llm_domain::{
    model_usage_tier::ModelRouteContext, provider::ProviderKind, FallbackPolicy, PrivacyPolicy,
    SafetyMode,
};
use astral_llm_providers::{
    GenerationMetadata, PromptMessage, PromptRole, ProviderGenerationRequest, SharedLlmProvider,
};
use serde_json::{json, Value};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};

pub struct Capture {
    pub request_line: String,
    pub headers: String,
    pub body: Value,
}

pub struct Reply {
    pub status: &'static str,
    pub location: Option<String>,
    pub body: Value,
}

async fn capture(stream: &mut TcpStream) -> Capture {
    let mut bytes = Vec::new();
    let end = loop {
        let mut chunk = [0; 1024];
        let count = stream.read(&mut chunk).await.expect("read headers");
        assert!(count > 0);
        bytes.extend_from_slice(&chunk[..count]);
        if let Some(position) = bytes.windows(4).position(|part| part == b"\r\n\r\n") {
            break position + 4;
        }
    };
    let headers = String::from_utf8(bytes[..end].to_vec()).expect("UTF-8 headers");
    let length = headers
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<usize>().expect("content length"))
        })
        .expect("content length header");
    while bytes.len() < end + length {
        let mut chunk = [0; 1024];
        let count = stream.read(&mut chunk).await.expect("read body");
        assert!(count > 0);
        bytes.extend_from_slice(&chunk[..count]);
    }
    Capture {
        request_line: headers.lines().next().expect("request line").to_owned(),
        headers,
        body: serde_json::from_slice(&bytes[end..end + length]).expect("JSON body"),
    }
}

pub async fn stub(replies: Vec<Reply>) -> (String, tokio::task::JoinHandle<Vec<Capture>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = format!("http://{}", listener.local_addr().expect("address"));
    let task = tokio::spawn(async move {
        let mut captures = Vec::new();
        let mut replies = replies.into_iter();
        loop {
            let wait = if captures.is_empty() {
                Duration::from_secs(5)
            } else {
                Duration::from_millis(250)
            };
            let Ok(accepted) = timeout(wait, listener.accept()).await else {
                break;
            };
            let (mut stream, _) = accepted.expect("accept");
            captures.push(capture(&mut stream).await);
            let reply = replies.next().expect("unexpected extra request");
            let location = reply
                .location
                .map(|url| format!("Location: {url}\r\n"))
                .unwrap_or_default();
            let body = reply.body.to_string();
            let response = format!("HTTP/1.1 {}\r\n{}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", reply.status, location, body.len(), body);
            stream
                .write_all(response.as_bytes())
                .await
                .expect("write response");
        }
        captures
    });
    (address, task)
}

pub fn success(body: Value) -> Reply {
    Reply {
        status: "200 OK",
        location: None,
        body,
    }
}

pub fn request(
    kind: ProviderKind,
    model: &str,
    safety_mode: SafetyMode,
) -> ProviderGenerationRequest {
    let registry = ModelCapabilityRegistry::bootstrap_dev_fallback();
    let capability = registry.require(&kind, model).expect("capability");
    let schema = json!({"type":"object", "properties":{"answer":{"type":"string"}}, "required":["answer"], "additionalProperties":false});
    let compiled = ProviderSchemaCompiler::compile(&schema, capability).expect("compile schema");
    ProviderGenerationRequest {
        model: model.into(),
        messages: vec![
            PromptMessage {
                role: PromptRole::System,
                content: "system".into(),
            },
            PromptMessage {
                role: PromptRole::Developer,
                content: "developer".into(),
            },
            PromptMessage {
                role: PromptRole::User,
                content: "question".into(),
            },
            PromptMessage {
                role: PromptRole::Assistant,
                content: "previous".into(),
            },
            PromptMessage {
                role: PromptRole::User,
                content: "continue".into(),
            },
        ],
        structured_schema: Some(compiled),
        reasoning_effort: None,
        temperature: Some(0.5),
        max_output_tokens: Some(128),
        safety_mode,
        timeout: Duration::from_secs(5),
        metadata: GenerationMetadata {
            run_id: "protocol-test".into(),
            request_id: None,
            product_code: "synthetic".into(),
            chapter_code: None,
            prompt_trace_step: None,
            prompt_trace_attempt: None,
            prompt_family: None,
            prompt_version: None,
        },
    }
}

pub fn router(provider: SharedLlmProvider, retries: u8) -> ProviderRouter {
    astral_llm_application::raw_provider_trace::configure_raw_provider_trace(
        astral_llm_application::raw_provider_trace::RawProviderTraceSettings {
            enabled: false,
            output_dir: Default::default(),
        },
    );
    ProviderRouter::new(
        build_provider_map(vec![provider]),
        FallbackPolicy {
            max_retries_per_provider: retries,
            ..FallbackPolicy::disabled()
        },
        Arc::new(ModelCapabilityRegistry::bootstrap_dev_fallback()),
        PrivacyPolicy::default(),
        Arc::new(ProviderCircuitBreaker::new(5, 60)),
        None,
    )
}

pub async fn generate(
    router: &ProviderRouter,
    request: ProviderGenerationRequest,
    kind: ProviderKind,
) -> Result<astral_llm_application::ProviderRouteResult, astral_llm_domain::GenerationError> {
    let model = request.model.clone();
    router
        .generate(
            request,
            kind,
            &model,
            false,
            true,
            ModelRouteContext::PrimaryReading,
        )
        .await
}
