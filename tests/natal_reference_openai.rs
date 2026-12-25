use std::io::{BufRead, Read, Write};
use std::io::{Error, ErrorKind, Result as IoResult};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use astral_llm_domain::provider::ProviderKind;
use astral_llm_providers::{
    LlmProvider, LlmProviderError, OpenAiProvider, PromptRole, ProviderGenerationRequest,
    ProviderGenerationResponse,
};
use async_trait::async_trait;
use serde_json::{json, Value};

type ResponseUsage = Option<(Option<u32>, Option<u32>)>;

pub struct CaptureOpenAi {
    inner: OpenAiProvider,
    pub requests: Mutex<Vec<ProviderGenerationRequest>>,
    pub usage: Mutex<Vec<ResponseUsage>>,
}

#[async_trait]
impl LlmProvider for CaptureOpenAi {
    fn kind(&self) -> ProviderKind {
        self.inner.kind()
    }
    fn capabilities(&self) -> astral_llm_domain::provider::ProviderCapabilities {
        self.inner.capabilities()
    }
    async fn generate(
        &self,
        request: ProviderGenerationRequest,
    ) -> Result<ProviderGenerationResponse, LlmProviderError> {
        self.requests.lock().unwrap().push(request.clone());
        let result = self.inner.generate(request).await;
        let usage = result
            .as_ref()
            .ok()
            .and_then(|response| response.usage.as_ref())
            .map(|usage| {
                (
                    usage.tokens_for(astral_llm_domain::TokenUsageType::Input),
                    usage.tokens_for(astral_llm_domain::TokenUsageType::Output),
                )
            });
        self.usage.lock().unwrap().push(usage);
        result
    }
}

pub struct LocalOpenAi {
    pub provider: Arc<CaptureOpenAi>,
    pub bodies: Arc<Mutex<Vec<Value>>>,
    thread: Option<JoinHandle<IoResult<()>>>,
    stop: Arc<AtomicBool>,
}

impl LocalOpenAi {
    pub fn new(responses: Vec<Option<String>>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let bodies = Arc::new(Mutex::new(Vec::new()));
        let recorded = bodies.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        listener.set_nonblocking(true).unwrap();
        let thread = thread::spawn(move || {
            for response in responses {
                let started = std::time::Instant::now();
                let stream = loop {
                    if stopped.load(Ordering::Acquire) {
                        return Ok(());
                    }
                    match listener.accept() {
                        Ok((stream, _)) => break stream,
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            assert!(
                                started.elapsed() < Duration::from_secs(30),
                                "missing OpenAI request"
                            );
                            thread::sleep(Duration::from_millis(2));
                        }
                        Err(e) => return Err(e),
                    }
                };
                handle(stream, response, &recorded)?;
            }
            Ok(())
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let provider = CaptureOpenAi {
            inner: OpenAiProvider::with_client(
                client,
                "synthetic-openai-key".to_string().into(),
                format!("http://{address}"),
            ),
            requests: Mutex::new(Vec::new()),
            usage: Mutex::new(Vec::new()),
        };
        Self {
            provider: Arc::new(provider),
            bodies,
            thread: Some(thread),
            stop,
        }
    }
}

impl Drop for LocalOpenAi {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let result = thread.join();
            if !std::thread::panicking() {
                result
                    .expect("local OpenAI thread")
                    .expect("local OpenAI transport");
            }
        }
    }
}

pub fn use_case(local: &LocalOpenAi) -> astral_llm_application::GenerateReadingUseCase {
    use astral_llm_application::{
        build_provider_map, GenerateReadingUseCase, ModelCapabilityRegistry, PromptCompiler,
        ProviderCircuitBreaker, ProviderRouter, ResponseValidator, SchemaRegistry,
    };
    use astral_llm_domain::{EngineDefaults, FallbackPolicy, PrivacyPolicy, ServiceLimits};
    let router = ProviderRouter::new(
        build_provider_map(vec![local.provider.clone()]),
        FallbackPolicy::disabled(),
        Arc::new(ModelCapabilityRegistry::bootstrap_dev_fallback()),
        PrivacyPolicy::default(),
        Arc::new(ProviderCircuitBreaker::new(5, 60)),
        None,
    );
    GenerateReadingUseCase::new(
        router,
        PromptCompiler::new(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../prompts")),
        ResponseValidator::new(Arc::new(SchemaRegistry::new())),
        EngineDefaults {
            provider: ProviderKind::OpenAi,
            model: "gpt-5-mini".into(),
        },
        ServiceLimits::default(),
        crate::llm_reference_support::test_catalog(),
        PrivacyPolicy::default(),
        true,
        None,
    )
}

fn handle(stream: TcpStream, response: Option<String>, bodies: &Mutex<Vec<Value>>) -> IoResult<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let mut reader = std::io::BufReader::new(stream);
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Err(ErrorKind::UnexpectedEof.into());
    }
    assert!(line.starts_with("POST /v1/responses "));
    let mut length = None;
    let mut authorized = false;
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        if line == "\r\n" {
            break;
        }
        let lower = line.to_ascii_lowercase();
        if let Some(value) = lower.strip_prefix("content-length:") {
            length = Some(
                value
                    .trim()
                    .parse::<usize>()
                    .map_err(|e| Error::new(ErrorKind::InvalidData, e))?,
            );
        }
        authorized |= lower.trim() == "authorization: bearer synthetic-openai-key";
    }
    assert!(authorized);
    let length =
        length.ok_or_else(|| Error::new(ErrorKind::InvalidData, "missing content length"))?;
    let mut bytes = vec![0; length];
    reader.read_exact(&mut bytes)?;
    bodies
        .lock()
        .unwrap()
        .push(serde_json::from_slice(&bytes).map_err(|e| Error::new(ErrorKind::InvalidData, e))?);
    let (status, body) = match response {
        Some(content) => (
            "200 OK",
            json!({"output_text":content,"usage":{"input_tokens":100,"output_tokens":200}})
                .to_string(),
        ),
        None => (
            "400 Bad Request",
            json!({"error":{"message":"synthetic unavailable"}}).to_string(),
        ),
    };
    write!(reader.into_inner(), "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
}

#[test]
fn interrupted_openai_headers_return_unexpected_eof() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    client
        .write_all(b"POST /v1/responses HTTP/1.1\r\nHost: local\r\n")
        .unwrap();
    client.shutdown(std::net::Shutdown::Write).unwrap();
    let (stream, _) = listener.accept().unwrap();
    let error = handle(stream, None, &Mutex::new(Vec::new())).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::UnexpectedEof);
}

pub fn expected_body(request: &ProviderGenerationRequest) -> Value {
    let input = request
        .messages
        .iter()
        .map(|message| {
            let role = match message.role {
                PromptRole::System | PromptRole::Developer => "developer",
                PromptRole::User => "user",
                PromptRole::Assistant => "assistant",
            };
            json!({"role":role,"content":[{"type":"input_text","text":message.content}]})
        })
        .collect::<Vec<_>>();
    let mut body = json!({"model":request.model,"input":input,"store":false});
    if let Some(value) = request.temperature {
        body["temperature"] = json!(value);
    }
    if let Some(value) = request.max_output_tokens {
        body["max_output_tokens"] = json!(value);
    }
    if let Some(value) = request.reasoning_effort {
        let effort = match value {
            astral_llm_domain::provider::ReasoningEffort::None
            | astral_llm_domain::provider::ReasoningEffort::Minimal => "minimal",
            astral_llm_domain::provider::ReasoningEffort::Low => "low",
            astral_llm_domain::provider::ReasoningEffort::Medium => "medium",
            astral_llm_domain::provider::ReasoningEffort::High => "high",
        };
        body["reasoning"] = json!({"effort":effort});
    }
    body["text"] = json!({"format":{"type":"json_schema","name":"structured_reading","schema":request.structured_schema.as_ref().unwrap(),"strict":true}});
    body
}
