use jsonschema::{Draft, JSONSchema};
use reqwest::Client;
use serde_json::Value;
use std::sync::OnceLock;

use astral_llm_domain::{GenerationError, GenerationErrorCode};

#[derive(Clone)]
pub struct CalculatorClient {
    base_url: String,
    api_key: Option<String>,
    client: Client,
    job: Option<JobCredentials>,
}

#[derive(Clone)]
struct JobCredentials {
    owner_secret: String,
    job_secret: String,
    idempotency_key: String,
    resume: bool,
}

pub enum NatalCalculationReply {
    Complete(Value),
    Progress { cursor: u64, total: u64 },
}

impl CalculatorClient {
    const SIMPLIFIED_NATAL_PATH: &'static str = "/v1/internal/calculations/natal/simplified";
    const FULL_NATAL_PATH: &'static str = "/v1/internal/calculations/natal";
    const HOROSCOPE_DAILY_NATAL_PATH: &'static str =
        "/v1/internal/calculations/horoscope/daily-natal";
    const HOROSCOPE_PERIOD_NATAL_PATH: &'static str =
        "/v1/internal/calculations/horoscope/period/natal";

    pub fn new(base_url: String, api_key: Option<String>, timeout_ms: u64) -> Result<Self, String> {
        let client = Client::builder()
            .timeout(std::time::Duration::from_millis(timeout_ms.max(1_000)))
            .build()
            .map_err(|err| format!("calculator HTTP client: {err}"))?;
        Ok(Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key,
            client,
            job: None,
        })
    }

    pub fn for_job(
        &self,
        owner_secret: &str,
        job_secret: &str,
        idempotency_key: &str,
        resume: bool,
    ) -> Self {
        let mut client = self.clone();
        client.job = Some(JobCredentials {
            owner_secret: owner_secret.into(),
            job_secret: job_secret.into(),
            idempotency_key: idempotency_key.into(),
            resume,
        });
        client
    }

    pub async fn calculate_simplified_natal(
        &self,
        request: &Value,
    ) -> Result<NatalCalculationReply, GenerationError> {
        self.natal_json(Self::SIMPLIFIED_NATAL_PATH, request, true)
            .await
    }

    pub async fn calculate_natal(
        &self,
        request: &Value,
    ) -> Result<NatalCalculationReply, GenerationError> {
        self.natal_json(Self::FULL_NATAL_PATH, request, false).await
    }

    pub async fn calculate_horoscope_daily_natal(
        &self,
        request: &Value,
    ) -> Result<Value, GenerationError> {
        self.horoscope_json(Self::HOROSCOPE_DAILY_NATAL_PATH, request, false)
            .await
    }

    pub async fn calculate_horoscope_period_natal(
        &self,
        request: &Value,
    ) -> Result<Value, GenerationError> {
        self.horoscope_json(Self::HOROSCOPE_PERIOD_NATAL_PATH, request, true)
            .await
    }

    async fn natal_json(
        &self,
        path: &str,
        request: &Value,
        simplified: bool,
    ) -> Result<NatalCalculationReply, GenerationError> {
        let (status, body) = self.post_json(path, request).await?;
        if status == reqwest::StatusCode::ACCEPTED {
            if request["request"]["input"]["precision"]["precision"] == "exact" {
                return Err(invalid_response());
            }
            return validate_progress(&body, path);
        }
        if status != reqwest::StatusCode::OK || !natal_schema(simplified).is_valid(&body) {
            return Err(invalid_response());
        }
        let valid = if request["request"]["input"]["precision"]["precision"] != "exact" {
            let body = body.clone();
            let request = request.clone();
            tokio::task::spawn_blocking(move || valid_natal(&body, &request, simplified))
                .await
                .map_err(|_| invalid_response())?
        } else {
            valid_natal(&body, request, simplified)
        };
        if !valid {
            return Err(invalid_response());
        }
        Ok(NatalCalculationReply::Complete(body))
    }

    async fn horoscope_json(
        &self,
        path: &str,
        request: &Value,
        period: bool,
    ) -> Result<Value, GenerationError> {
        let (status, body) = self.post_json(path, request).await?;
        let version = if period {
            "horoscope_period_calculation_response_v2"
        } else {
            "horoscope_calculation_response_v2"
        };
        if status != reqwest::StatusCode::OK
            || body["contract_version"] != version
            || body["facts"]["astrology_profile"] != request["selection"]["astrology_profile"]
            || body["facts"]["reference_version_id"] != request["selection"]["reference_version_id"]
            || body["projection"]["service_code"] != request["request"]["service_code"]
            || !body["facts"]["days"].is_object()
            || !body["projection"].is_object()
        {
            return Err(invalid_response());
        }
        Ok(body)
    }

    async fn post_json(
        &self,
        path: &str,
        request: &Value,
    ) -> Result<(reqwest::StatusCode, Value), GenerationError> {
        let url = format!("{}{}", self.base_url, path);
        let mut builder = self.client.post(url).json(request);
        if let Some(key) = &self.api_key {
            builder = builder
                .header("X-API-Key", key)
                .header("Authorization", format!("Bearer {key}"));
        }
        if let Some(job) = &self.job {
            let natal = path == Self::FULL_NATAL_PATH || path == Self::SIMPLIFIED_NATAL_PATH;
            let window = natal && request["request"]["input"]["precision"]["precision"] != "exact";
            let secret = if window {
                &job.job_secret
            } else {
                &job.owner_secret
            };
            if window {
                builder = builder.header("X-Window-Requester-Secret", &job.owner_secret);
            }
            builder = builder.header("X-Window-Resume-Secret", secret);
            builder = builder.header("Idempotency-Key", &job.idempotency_key);
            if window && job.resume {
                builder = builder.header("X-Window-Resume", "true");
            }
        }

        let response = builder.send().await.map_err(|_err| {
            GenerationError::with_details(
                GenerationErrorCode::ProviderUnavailable,
                "calculator request failed",
                Value::Null,
            )
        })?;

        let status = response.status();
        if !status.is_success() {
            let body = response.json::<Value>().await.ok();
            let window_code = body.as_ref().and_then(|v| v["error"]["code"].as_str());
            let window = (path == Self::FULL_NATAL_PATH || path == Self::SIMPLIFIED_NATAL_PATH)
                && request["request"]["input"]["precision"]["precision"] != "exact"
                && self.job.is_some();
            if let Some(rejection) = window.then_some(window_code).flatten().and_then(|code| {
                astral_llm_domain::integration::WindowRejection::from_response(
                    status.as_u16(),
                    code,
                )
            }) {
                return Err(GenerationError::with_details(
                    GenerationErrorCode::InvalidInput,
                    "calculator request rejected",
                    serde_json::json!({"window_rejection": rejection}),
                ));
            }
            let code = if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
                GenerationErrorCode::ProviderRateLimited
            } else if status.is_server_error() || status == reqwest::StatusCode::REQUEST_TIMEOUT {
                GenerationErrorCode::ProviderUnavailable
            } else {
                GenerationErrorCode::InvalidInput
            };
            return Err(GenerationError::new(code, "calculator request rejected"));
        }
        let body: Value = response.json().await.map_err(|_err| {
            GenerationError::with_details(
                GenerationErrorCode::ProviderUnavailable,
                "calculator response parse failed",
                Value::Null,
            )
        })?;

        Ok((status, body))
    }
}

fn invalid_response() -> GenerationError {
    GenerationError::new(
        GenerationErrorCode::ProviderUnavailable,
        "invalid calculator response",
    )
}

fn natal_schema(simplified: bool) -> &'static JSONSchema {
    static SCHEMAS: OnceLock<[JSONSchema; 2]> = OnceLock::new();
    let schemas = SCHEMAS.get_or_init(|| {
        let parse =
            |schema: &str| serde_json::from_str::<Value>(schema).expect("valid natal schema");
        let mut options = JSONSchema::options();
        options.with_draft(Draft::Draft202012);
        for source in [
            astral_contracts::natal::FACTS_SCHEMA,
            astral_contracts::natal::STRUCTURED_SCHEMA,
            astral_contracts::natal::PROJECTION_SCHEMA,
        ] {
            let schema = parse(source);
            let id = schema["$id"]
                .as_str()
                .expect("natal schema identifier")
                .to_owned();
            options.with_document(id, schema);
        }
        [
            astral_contracts::natal::FULL_SCHEMA,
            astral_contracts::natal::SIMPLE_SCHEMA,
        ]
        .map(|source| {
            options
                .compile(&parse(source))
                .expect("local natal schema compiles")
        })
    });
    &schemas[usize::from(simplified)]
}

fn validate_progress(body: &Value, path: &str) -> Result<NatalCalculationReply, GenerationError> {
    let object = body.as_object().ok_or_else(invalid_response)?;
    let instruction = &body["resume_instruction"];
    let headers = instruction["headers"]
        .as_array()
        .ok_or_else(invalid_response)?;
    let cursor = body["cursor"].as_u64().ok_or_else(invalid_response)?;
    let total = body["total"].as_u64().ok_or_else(invalid_response)?;
    if object.len() != 6
        || body["contract_version"] != "calculation_progress_v1"
        || body["status"] != "progress"
        || body["resume"] != true
        || instruction.as_object().is_none_or(|o| o.len() != 5)
        || instruction["method"] != "POST"
        || instruction["path"] != path
        || instruction["body"] != "unchanged"
        || instruction["resume_header_value"] != "true"
        || headers.len() != 3
        || ![
            "idempotency-key",
            "x-window-resume-secret",
            "x-window-resume",
        ]
        .iter()
        .all(|h| headers.iter().any(|v| v == h))
        || cursor == 0
        || cursor >= total
    {
        return Err(invalid_response());
    }
    Ok(NatalCalculationReply::Progress { cursor, total })
}

fn valid_natal(body: &Value, request: &Value, simplified: bool) -> bool {
    let version = if simplified {
        "astro_simplified_natal_response_v2"
    } else {
        "astro_engine_response_v2"
    };
    let input = &request["request"]["input"];
    let selection = &request["request"]["selection"];
    let precision = &input["precision"];
    if body["response_contract_version"] != version
        || selection["astrology_profile"].is_null()
        || selection["reference_version_id"]
            .as_i64()
            .is_none_or(|id| id <= 0)
    {
        return false;
    }
    let exact = precision["precision"] == "exact";
    if !exact {
        let result = &body["result"];
        let product = if simplified { "simplified" } else { "natal" };
        return body["status"] == "complete"
            && result["versions"]["product"] == product
            && result["versions"]["reference"] == selection["reference_version_id"]
            && result["facts"]["profile"][0] == selection["astrology_profile"]
            && same_precision(&result["precision"], precision)
            && serde_json::from_value::<astral_contracts::CivilPrecision>(precision.clone())
                .ok()
                .is_some_and(|p| {
                    astral_contracts::natal::identity::matches_window(
                        input["date"].as_str().unwrap_or_default(),
                        &p,
                        result,
                    )
                })
            && result["facts"].is_object()
            && result.get("simplified").is_some();
    }
    if body.get("status").is_some() {
        return false;
    }
    let payload_valid = if simplified {
        body["simplified_payload"]["payload_contract"] == "natal_simplified_structured_v1"
            && body["simplified_payload"]["payload"].is_object()
            && body["llm_payload"]["profile_code"] == "natal_simplified"
    } else {
        body["calculation_result"]["status"] == "completed"
            && body["audit_payload"]["contract_version"] == "natal_structured_v14"
            && body["audit_payload"]["payload"].is_object()
            && body["llm_payload"]["contract_version"] == "llm_projection_natal_v1"
    };
    if !payload_valid {
        return false;
    }
    let facts = if simplified {
        &body["facts"]["data"]
    } else {
        &body["facts"]
    };
    if simplified && input["location"].is_null() && body["facts"]["scope"] == "sky" {
        return facts["profile"][0] == selection["astrology_profile"]
            && serde_json::from_value::<astral_contracts::CivilPrecision>(precision.clone())
                .ok()
                .is_some_and(|p| {
                    astral_contracts::natal::identity::matches_sky(
                        input["date"].as_str().unwrap_or_default(),
                        &p,
                        facts,
                    )
                });
    }
    let resolved = &facts["input"];
    let location = &input["location"];
    facts["contract_version"] == "natal_facts_v1"
        && facts["precision"]["state"] == "exact"
        && facts["provenance"]["astrology_profile"] == selection["astrology_profile"]
        && facts["dictionary"]["profile"]["reference_version_id"]
            == selection["reference_version_id"]
        && resolved["civil_date"] == input["date"]
        && resolved["timezone"] == precision["timezone"]
        && same_time(&resolved["civil_time"], &precision["time"])
        && resolved["latitude_deg"] == location["latitude_deg"]
        && resolved["longitude_deg"] == location["longitude_deg"]
        && same_precision(&facts["provenance"]["civil_precision"], precision)
}

fn same_time(left: &Value, right: &Value) -> bool {
    let (Some(left), Some(right)) = (left.as_str(), right.as_str()) else {
        return false;
    };
    let parse = |time| {
        chrono::NaiveTime::parse_from_str(time, "%H:%M:%S")
            .or_else(|_| chrono::NaiveTime::parse_from_str(time, "%H:%M"))
            .ok()
    };
    parse(left).is_some_and(|time| Some(time) == parse(right))
}

fn same_precision(left: &Value, right: &Value) -> bool {
    let normalize = |value: &Value| {
        serde_json::from_value::<astral_contracts::CivilPrecision>(value.clone())
            .ok()
            .and_then(|precision| serde_json::to_value(precision).ok())
    };
    normalize(left).is_some_and(|precision| Some(precision) == normalize(right))
}

pub fn calculator_base_url_from_env() -> String {
    let host = std::env::var("ASTRAL_CALCULATOR_HOST")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "127.0.0.1".into());
    let port = std::env::var("ASTRAL_CALCULATOR_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8080);
    format!("http://{host}:{port}")
}

pub fn calculator_api_key_from_env() -> Option<String> {
    std::env::var("ASTRAL_CALCULATOR_API_KEY")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}
