use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

use axum::{
    body::{to_bytes, Body},
    extract::State,
    http::{Request, StatusCode},
    response::{IntoResponse, Response},
    routing::any,
    Router,
};
use tokio::{sync::Semaphore, task::JoinHandle};

pub struct Proxy {
    target: String,
    client: reqwest::Client,
    pause: AtomicBool,
    gate: Mutex<Option<Arc<Semaphore>>>,
    fail: AtomicBool,
    committed: Semaphore,
    pub statuses: Mutex<Vec<u16>>,
}

impl Proxy {
    pub async fn start(
        pool: sqlx::PgPool,
        key: &str,
    ) -> (String, Arc<Self>, JoinHandle<()>, JoinHandle<()>) {
        let (target, calculator) = calculation_support::start_calculator(pool, key, 1).await;
        let proxy = Arc::new(Self {
            target,
            client: reqwest::Client::new(),
            pause: AtomicBool::new(false),
            gate: Mutex::default(),
            fail: AtomicBool::new(false),
            committed: Semaphore::new(0),
            statuses: Mutex::default(),
        });
        let app = Router::new()
            .fallback(any(forward))
            .with_state(proxy.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (url, proxy, server, calculator)
    }

    pub fn pause_next(&self) {
        let mut gate = self.gate.lock().unwrap();
        assert!(gate.is_none());
        *gate = Some(Arc::new(Semaphore::new(0)));
        self.pause.store(true, Ordering::SeqCst);
    }
    pub fn fail_next(&self) {
        self.fail.store(true, Ordering::SeqCst);
    }
    pub async fn wait_committed(&self) {
        self.committed.acquire().await.unwrap().forget();
    }
    pub fn resume(&self) {
        self.gate.lock().unwrap().take().unwrap().add_permits(1);
    }
    pub fn calls(&self) -> usize {
        self.statuses.lock().unwrap().len()
    }
}

async fn forward(State(proxy): State<Arc<Proxy>>, request: Request<Body>) -> Response {
    let (parts, body) = request.into_parts();
    let bytes = to_bytes(body, 4 * 1024 * 1024).await.unwrap();
    if proxy.fail.swap(false, Ordering::SeqCst) {
        proxy.statuses.lock().unwrap().push(422);
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            axum::Json(serde_json::json!({"error":"recette"})),
        )
            .into_response();
    }
    let mut headers = parts.headers;
    headers.remove("host");
    let response = proxy
        .client
        .post(format!("{}{}", proxy.target, parts.uri))
        .headers(headers)
        .body(bytes)
        .send()
        .await
        .unwrap();
    let status = response.status();
    let body = response.bytes().await.unwrap();
    proxy.statuses.lock().unwrap().push(status.as_u16());
    if proxy.pause.swap(false, Ordering::SeqCst) {
        let pause = proxy.gate.lock().unwrap().clone().unwrap();
        proxy.committed.add_permits(1);
        pause.acquire().await.unwrap().forget();
    }
    (
        status,
        axum::Json(serde_json::from_slice::<serde_json::Value>(&body).unwrap()),
    )
        .into_response()
}
