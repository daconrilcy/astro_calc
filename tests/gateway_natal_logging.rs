use std::{
    io::{self, Write},
    sync::{Arc, Mutex},
};

use axum::http::StatusCode;

use super::gateway_natal_setup::{key, Harness, SECRET};

#[derive(Clone, Default)]
struct LogBuffer(Arc<Mutex<Vec<u8>>>);

impl Write for LogBuffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn credentials_are_absent_from_logs_and_responses() {
    let output = LogBuffer::default();
    let writer = output.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    tracing::info!("p9 credential logging check");
    let harness = Harness::new().await;
    let id = key();
    let (status, response) = harness
        .post(
            "/v2/natal/full/free/inspect",
            &harness.request("modern"),
            &id,
            SECRET,
            false,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{response}");
    assert!(!response.to_string().contains(&id));
    let bytes = output.0.lock().unwrap().clone();
    let logs = String::from_utf8(bytes).unwrap();
    assert!(logs.contains("p9 credential logging check"));
    assert!(!logs.contains(SECRET));
    assert!(!logs.contains(&id));
    assert!(!logs.contains("p9-calculator-recipe-key"));
}
