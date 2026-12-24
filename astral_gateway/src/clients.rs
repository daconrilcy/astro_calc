use async_trait::async_trait;
use reqwest::{Client, StatusCode};
use serde::Serialize;
use serde_json::Value;

use crate::{
    error::GatewayError,
    ports::{CalculationAccess, CalculatorPort, LlmPort},
};

#[derive(Clone)]
pub struct HttpCalculatorClient {
    base_url: String,
    api_key: Option<String>,
    client: Client,
}

impl HttpCalculatorClient {
    const SIMPLIFIED_NATAL_PATH: &'static str = "/v1/internal/calculations/natal/simplified";
    const FULL_NATAL_PATH: &'static str = "/v1/internal/calculations/natal";
    const HOROSCOPE_DAILY_NATAL_PATH: &'static str =
        "/v1/internal/calculations/horoscope/daily-natal";
    const HOROSCOPE_PERIOD_NATAL_PATH: &'static str =
        "/v1/internal/calculations/horoscope/period/natal";

    pub fn new(base_url: String, api_key: Option<String>, timeout_ms: u64) -> Result<Self, String> {
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_millis(timeout_ms.max(1_000)))
            .build()
            .map_err(|err| format!("calculator HTTP client: {err}"))?;
        Ok(Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key,
            client,
        })
    }

    async fn post_calculation(
        &self,
        path: &str,
        request: &Value,
        access: Option<&CalculationAccess>,
    ) -> Result<Value, GatewayError> {
        let mut builder = self
            .client
            .post(format!("{}{}", self.base_url, path))
            .json(request);
        if let Some(key) = &self.api_key {
            builder = builder
                .header("X-API-Key", key)
                .header("Authorization", format!("Bearer {key}"));
        }
        if let Some(access) = access {
            builder = builder
                .header("idempotency-key", &access.idempotency_key)
                .header("x-window-resume-secret", &access.resume_secret);
            if access.resume {
                builder = builder.header("x-window-resume", "true");
            }
        }
        let response = builder.send().await.map_err(|err| {
            if err.is_timeout() {
                GatewayError::Timeout
            } else {
                GatewayError::unavailable("CALCULATOR_UNAVAILABLE")
            }
        })?;
        let status = response.status();
        let body = response
            .json::<Value>()
            .await
            .map_err(|_| GatewayError::invalid_upstream())?;
        if !status.is_success() {
            return Err(GatewayError::calculator(status.as_u16(), &body));
        }
        let progress = body["contract_version"] == "calculation_progress_v1";
        if (status == StatusCode::ACCEPTED) != progress || !matches!(status.as_u16(), 200 | 202) {
            return Err(GatewayError::invalid_upstream());
        }
        Ok(body)
    }
}

#[async_trait]
impl CalculatorPort for HttpCalculatorClient {
    async fn calculate_simplified_natal(
        &self,
        request: &Value,
        access: &CalculationAccess,
    ) -> Result<Value, GatewayError> {
        self.post_calculation(Self::SIMPLIFIED_NATAL_PATH, request, Some(access))
            .await
    }

    async fn calculate_full_natal(
        &self,
        request: &Value,
        access: &CalculationAccess,
    ) -> Result<Value, GatewayError> {
        self.post_calculation(Self::FULL_NATAL_PATH, request, Some(access))
            .await
    }

    async fn calculate_horoscope_daily_natal(
        &self,
        request: &Value,
        access: &CalculationAccess,
    ) -> Result<Value, GatewayError> {
        self.post_calculation(Self::HOROSCOPE_DAILY_NATAL_PATH, request, Some(access))
            .await
    }

    async fn calculate_horoscope_period_natal(
        &self,
        request: &Value,
        access: &CalculationAccess,
    ) -> Result<Value, GatewayError> {
        self.post_calculation(Self::HOROSCOPE_PERIOD_NATAL_PATH, request, Some(access))
            .await
    }
}

#[derive(Clone)]
pub struct HttpLlmClient {
    base_url: String,
    api_key: Option<String>,
    client: Client,
}

impl HttpLlmClient {
    const MAX_TIMEOUT_RETRIES: u8 = 1;

    pub fn new(base_url: String, api_key: Option<String>, timeout_ms: u64) -> Result<Self, String> {
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_millis(timeout_ms.max(1_000)))
            .build()
            .map_err(|err| format!("llm HTTP client: {err}"))?;
        Ok(Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key,
            client,
        })
    }

    async fn post_internal_json(&self, path: &str, request: &Value) -> Result<Value, GatewayError> {
        let url = format!("{}{}", self.base_url, path);
        let response = self.send_llm_json_with_timeout_retry(&url, request).await?;
        response
            .json::<Value>()
            .await
            .map_err(|_| GatewayError::upstream("llm response parse failed".to_string()))
    }

    async fn post_horoscope_builder(
        &self,
        path: &str,
        request: &Value,
        retry_timeout: bool,
    ) -> Result<Value, GatewayError> {
        let url = format!("{}{}", self.base_url, path);
        let mut retries = 0;
        loop {
            match self.send_llm_json_once(&url, request).await {
                Ok(response) => {
                    return response
                        .json()
                        .await
                        .map_err(|_| GatewayError::invalid_upstream());
                }
                Err(LlmHttpError::Timeout)
                    if retry_timeout && retries < Self::MAX_TIMEOUT_RETRIES =>
                {
                    retries += 1;
                    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                }
                Err(LlmHttpError::Timeout) => return Err(GatewayError::Timeout),
                Err(LlmHttpError::Rejected { status })
                    if status == StatusCode::BAD_REQUEST
                        || status == StatusCode::UNPROCESSABLE_ENTITY =>
                {
                    return Err(GatewayError::calculator(
                        422,
                        &serde_json::json!({"error":{"code":"INVALID_HOROSCOPE_INPUT"}}),
                    ));
                }
                Err(_) => return Err(GatewayError::invalid_upstream()),
            }
        }
    }

    async fn post_internal_json_without_retry(
        &self,
        path: &str,
        request: &Value,
    ) -> Result<Value, GatewayError> {
        let url = format!("{}{}", self.base_url, path);
        let response = self.send_llm_json_without_retry(&url, request).await?;
        response
            .json::<Value>()
            .await
            .map_err(|_| GatewayError::upstream("llm response parse failed".to_string()))
    }

    async fn get_internal_json(&self, path: &str) -> Result<Value, GatewayError> {
        let url = format!("{}{}", self.base_url, path);
        let mut builder = self.client.get(url);
        if let Some(key) = &self.api_key {
            builder = builder
                .header("X-API-Key", key)
                .header("Authorization", format!("Bearer {key}"));
        }
        let response = builder
            .send()
            .await
            .map_err(|_| GatewayError::upstream("llm request failed".to_string()))?;
        let status = response.status();
        if !status.is_success() {
            return Err(GatewayError::upstream(format!(
                "llm rejected request: status={} body={}",
                status, "<redacted>"
            )));
        }
        response
            .json::<Value>()
            .await
            .map_err(|_| GatewayError::upstream("llm response parse failed".to_string()))
    }

    async fn send_llm_json_with_timeout_retry<T: Serialize + ?Sized>(
        &self,
        url: &str,
        request: &T,
    ) -> Result<reqwest::Response, GatewayError> {
        let mut attempt = 0;
        loop {
            let response = self.send_llm_json_once(url, request).await;
            match response {
                Ok(response) => return Ok(response),
                Err(LlmHttpError::Timeout) if attempt < Self::MAX_TIMEOUT_RETRIES => {
                    attempt += 1;
                    tracing::warn!(
                        attempt,
                        max_retries = Self::MAX_TIMEOUT_RETRIES,
                        error = "timeout",
                        "llm request timed out, retrying"
                    );
                    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                }
                Err(LlmHttpError::Timeout) => return Err(GatewayError::Timeout),
                Err(LlmHttpError::Rejected { status }) => {
                    return Err(GatewayError::upstream(format!(
                        "llm rejected request: status={} body={}",
                        status, "<redacted>"
                    )));
                }
                Err(LlmHttpError::Transport(message)) => {
                    return Err(GatewayError::upstream(format!(
                        "llm request failed: {message}"
                    )));
                }
            }
        }
    }

    async fn send_llm_json_without_retry<T: Serialize + ?Sized>(
        &self,
        url: &str,
        request: &T,
    ) -> Result<reqwest::Response, GatewayError> {
        match self.send_llm_json_once(url, request).await {
            Ok(response) => Ok(response),
            Err(LlmHttpError::Timeout) => Err(GatewayError::Timeout),
            Err(LlmHttpError::Rejected { status }) => Err(GatewayError::upstream(format!(
                "llm rejected request: status={} body={}",
                status, "<redacted>"
            ))),
            Err(LlmHttpError::Transport(message)) => Err(GatewayError::upstream(format!(
                "llm request failed: {message}"
            ))),
        }
    }

    async fn send_llm_json_once<T: Serialize + ?Sized>(
        &self,
        url: &str,
        request: &T,
    ) -> Result<reqwest::Response, LlmHttpError> {
        let mut builder = self.client.post(url).json(request);
        if let Some(key) = &self.api_key {
            builder = builder
                .header("X-API-Key", key)
                .header("Authorization", format!("Bearer {key}"));
        }
        let response = builder.send().await.map_err(|err| {
            if err.is_timeout() {
                LlmHttpError::Timeout
            } else {
                LlmHttpError::Transport("transport unavailable".into())
            }
        })?;
        let status = response.status();
        if status == StatusCode::REQUEST_TIMEOUT {
            return Err(LlmHttpError::Timeout);
        }
        if !status.is_success() {
            return Err(LlmHttpError::Rejected { status });
        }
        Ok(response)
    }
}

enum LlmHttpError {
    Timeout,
    Rejected { status: StatusCode },
    Transport(String),
}

#[async_trait]
impl LlmPort for HttpLlmClient {
    async fn generate_reading(&self, request: &Value) -> Result<Value, GatewayError> {
        let url = format!("{}/v1/internal/readings/render", self.base_url);
        let response = self.send_llm_json_with_timeout_retry(&url, request).await?;
        let body = response
            .json::<Value>()
            .await
            .map_err(|_| GatewayError::upstream("llm response parse failed".to_string()))?;
        Ok(body)
    }

    async fn prepare_natal_explanations(&self, request: &Value) -> Result<Value, GatewayError> {
        self.post_internal_json_without_retry("/v1/internal/natal/explanations/prepare", request)
            .await
    }

    async fn build_horoscope_daily_calculation_request(
        &self,
        request: &Value,
    ) -> Result<Value, GatewayError> {
        self.post_horoscope_builder(
            "/v1/internal/horoscope/daily/calculation-request",
            request,
            true,
        )
        .await
    }

    async fn build_horoscope_period_calculation_request(
        &self,
        request: &Value,
    ) -> Result<Value, GatewayError> {
        self.post_horoscope_builder(
            "/v1/internal/horoscope/period/calculation-request",
            request,
            false,
        )
        .await
    }

    async fn render_horoscope_daily_gateway(&self, request: &Value) -> Result<Value, GatewayError> {
        self.post_internal_json("/v1/internal/horoscope/daily/render-gateway", request)
            .await
    }

    async fn render_horoscope_period_gateway(
        &self,
        request: &Value,
    ) -> Result<Value, GatewayError> {
        self.post_internal_json_without_retry(
            "/v1/internal/horoscope/period/render-gateway",
            request,
        )
        .await
    }

    async fn get_run_audit(&self, run_id: &str) -> Result<Value, GatewayError> {
        self.get_internal_json(&format!("/v1/runs/{run_id}")).await
    }
}
