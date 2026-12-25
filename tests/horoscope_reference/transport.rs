use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use astral_llm_domain::provider::{ProviderCapabilities, ProviderKind};
use astral_llm_providers::{
    LlmProvider, LlmProviderError, MistralProvider, ProviderGenerationRequest,
    ProviderGenerationResponse,
};
use async_trait::async_trait;
use serde_json::{json, Value};

pub struct CaptureMistral {
    inner: MistralProvider,
    pub requests: Mutex<Vec<ProviderGenerationRequest>>,
}

#[async_trait]
impl LlmProvider for CaptureMistral {
    fn kind(&self) -> ProviderKind {
        self.inner.kind()
    }

    fn capabilities(&self) -> ProviderCapabilities {
        self.inner.capabilities()
    }

    async fn generate(
        &self,
        request: ProviderGenerationRequest,
    ) -> Result<ProviderGenerationResponse, LlmProviderError> {
        self.requests.lock().unwrap().push(request.clone());
        self.inner.generate(request).await
    }
}

pub struct LocalMistral {
    pub provider: Arc<CaptureMistral>,
    pub bodies: Arc<Mutex<Vec<Value>>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<std::io::Result<()>>>,
}

impl LocalMistral {
    pub fn new(responses: Vec<String>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let bodies = Arc::new(Mutex::new(Vec::new()));
        let recorded = bodies.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = thread::spawn(move || {
            let mut responses = responses.into_iter();
            while !stopped.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        read_request(stream, &mut responses, &recorded)?;
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2));
                    }
                    Err(error) => return Err(error),
                }
            }
            Ok(())
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let provider = CaptureMistral {
            inner: MistralProvider::with_client(
                client,
                "synthetic-mistral-key".to_string().into(),
                format!("http://{address}"),
            ),
            requests: Mutex::new(Vec::new()),
        };
        Self {
            provider: Arc::new(provider),
            bodies,
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for LocalMistral {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let result = thread.join();
            if !std::thread::panicking() {
                result
                    .expect("local Mistral thread")
                    .expect("local Mistral transport");
            }
        }
    }
}

fn read_request(
    stream: TcpStream,
    responses: &mut impl Iterator<Item = String>,
    recorded: &Mutex<Vec<Value>>,
) -> std::io::Result<()> {
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let mut reader = std::io::BufReader::new(stream);
    let mut line = String::new();
    if std::io::BufRead::read_line(&mut reader, &mut line)? == 0 {
        return Err(std::io::ErrorKind::UnexpectedEof.into());
    }
    assert!(line.starts_with("POST /v1/chat/completions "));
    let mut length = None;
    let mut authorized = false;
    loop {
        line.clear();
        if std::io::BufRead::read_line(&mut reader, &mut line)? == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        if line == "\r\n" {
            break;
        }
        let lower = line.to_ascii_lowercase();
        if let Some(value) = lower.strip_prefix("content-length:") {
            length = Some(value.trim().parse::<usize>().unwrap());
        }
        authorized |= lower.trim() == "authorization: bearer synthetic-mistral-key";
    }
    assert!(authorized);
    let mut bytes = vec![0; length.expect("content length")];
    reader.read_exact(&mut bytes).unwrap();
    let body = serde_json::from_slice(&bytes).unwrap();
    recorded.lock().unwrap().push(body);
    let content = responses.next().expect("unexpected provider attempt");
    let response = json!({
        "choices": [{"message": {"content": content}, "finish_reason": "stop"}],
        "usage": {"prompt_tokens": 100, "completion_tokens": 200}
    })
    .to_string();
    let mut stream = reader.into_inner();
    write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", response.len(), response).unwrap();
    Ok(())
}

#[test]
fn interrupted_headers_return_unexpected_eof() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    client
        .write_all(b"POST /v1/chat/completions HTTP/1.1\r\nHost: local\r\n")
        .unwrap();
    client.shutdown(std::net::Shutdown::Write).unwrap();
    let (stream, _) = listener.accept().unwrap();
    let error = read_request(stream, &mut std::iter::empty(), &Mutex::new(Vec::new())).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::UnexpectedEof);
}
