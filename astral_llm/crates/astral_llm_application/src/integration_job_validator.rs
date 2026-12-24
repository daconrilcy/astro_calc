use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

use jsonschema::{Draft, JSONSchema};
use serde_json::Value;

use astral_contracts::{
    horoscope_request_contract_version, HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE,
    HOROSCOPE_BASIC_NEXT_7_DAYS_NATAL_SERVICE_CODE, HOROSCOPE_FREE_DAILY_SERVICE_CODE,
    HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE,
    HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE,
    HOROSCOPE_PREMIUM_NEXT_7_DAYS_NATAL_SERVICE_CODE,
};
use astral_llm_domain::{
    integration::{IntegrationService, ServiceAvailability},
    GenerationError, GenerationErrorCode,
};

pub(crate) fn supports_service_contract(service: &IntegrationService) -> bool {
    let (contract, profile) = match service.service_code.as_str() {
        "natal_simplified" => ("astro_simplified_natal_request_v2", "natal_simplified"),
        "natal_light" => ("astro_engine_request_v2", "natal_light"),
        "natal_basic" => ("astro_engine_request_v2", "natal_basic"),
        "natal_premium" => ("astro_engine_request_v2", "natal_premium"),
        "natal_premium_plus" => ("astro_engine_request_v2", "natal_premium_plus"),
        "natal_light_from_payload" => ("generate_reading_request_v1", "natal_light"),
        "natal_basic_from_payload" => ("generate_reading_request_v1", "natal_basic"),
        "natal_premium_from_payload" => ("generate_reading_request_v1", "natal_premium"),
        "natal_premium_plus_from_payload" => ("generate_reading_request_v1", "natal_premium_plus"),
        "natal_simplified_from_payload" => ("generate_reading_request_v1", "natal_simplified"),
        HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE
        | HOROSCOPE_BASIC_NEXT_7_DAYS_NATAL_SERVICE_CODE
        | HOROSCOPE_FREE_DAILY_SERVICE_CODE
        | HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE => {
            let Some(contract) = horoscope_request_contract_version(&service.service_code) else {
                return false;
            };
            (contract, "natal_basic")
        }
        HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE
        | HOROSCOPE_PREMIUM_NEXT_7_DAYS_NATAL_SERVICE_CODE => {
            let Some(contract) = horoscope_request_contract_version(&service.service_code) else {
                return false;
            };
            (contract, "natal_premium")
        }
        _ => return false,
    };
    service.payload_contract == contract
        && service.profile_code == profile
        && service.service_request_contract
            == if service.is_from_payload() {
                "integration_job_request_v1"
            } else {
                "integration_job_request_v2"
            }
}

pub struct IntegrationJobValidator {
    envelope_validator: JSONSchema,
    payload_validators: HashMap<String, JSONSchema>,
}

#[derive(Debug, Clone)]
pub struct ValidatedIntegrationJob {
    pub service_code: String,
    pub profile_code: String,
    pub envelope: Value,
    pub payload: Value,
    pub user_language: String,
    pub audience_level: String,
}

impl IntegrationJobValidator {
    pub fn new() -> Self {
        let compile = |filename, dir| compile_schema(load_schema(filename, dir));
        let envelope_validator = compile(
            "integration_job_request_v2.schema.json",
            contracts_llm_dir(),
        );

        let mut payload_validators = HashMap::new();
        for (contract, dir, filename) in [
            (
                "astro_simplified_natal_request_v2",
                contracts_calculator_dir(),
                "astro_simplified_natal_request_v2.schema.json",
            ),
            (
                "generate_reading_request_v1",
                contracts_llm_dir(),
                "generate_reading_request_v1.schema.json",
            ),
            (
                "astro_engine_request_v2",
                contracts_calculator_dir(),
                "astro_engine_request_v2.schema.json",
            ),
            (
                "horoscope_basic_daily_natal_request_v3",
                contracts_llm_dir(),
                "horoscope_basic_daily_natal_request_v3.schema.json",
            ),
            (
                "horoscope_daily_natal_request_v3",
                contracts_llm_dir(),
                "horoscope_daily_natal_request_v3.schema.json",
            ),
            (
                "horoscope_premium_daily_local_request_v3",
                contracts_llm_dir(),
                "horoscope_premium_daily_local_request_v3.schema.json",
            ),
            (
                "horoscope_period_natal_request_v3",
                contracts_llm_dir(),
                "horoscope_period_natal_request_v3.schema.json",
            ),
        ] {
            payload_validators.insert(contract.to_string(), compile(filename, dir));
        }

        Self {
            envelope_validator,
            payload_validators,
        }
    }

    pub fn validate_envelope(&self, body: &Value) -> Result<Value, GenerationError> {
        validate_structure(&self.envelope_validator, body, "invalid job envelope")?;
        Ok(body.clone())
    }

    pub fn validate_service_available(service: &IntegrationService) -> Result<(), GenerationError> {
        if service.availability.is_submittable() {
            return Ok(());
        }
        Err(GenerationError::with_details(
            GenerationErrorCode::InvalidInput,
            format!("service not available: {}", service.service_code),
            Value::Null,
        ))
    }

    pub fn validate_payload_contract(
        &self,
        service: &IntegrationService,
        payload: &Value,
    ) -> Result<(), GenerationError> {
        if !supports_service_contract(service) {
            return Err(GenerationError::with_details(
                GenerationErrorCode::SchemaValidationFailed,
                "service contract or profile mismatch",
                Value::Null,
            ));
        }
        if let Some(version) = payload
            .get("request_contract_version")
            .and_then(Value::as_str)
        {
            if version != service.payload_contract && !service.is_from_payload() {
                return Err(GenerationError::new(
                    GenerationErrorCode::SchemaValidationFailed,
                    "unsupported payload contract version",
                ));
            }
        }
        let validator = &self.payload_validators[&service.payload_contract];
        validate_structure(validator, payload, "invalid payload structure")?;
        if matches!(
            service.payload_contract.as_str(),
            "astro_engine_request_v2" | "astro_simplified_natal_request_v2"
        ) && payload.get("calculation_type").and_then(Value::as_str) != Some("natal")
        {
            return Err(GenerationError::new(
                GenerationErrorCode::SchemaValidationFailed,
                "calculation type does not match service",
            ));
        }
        if let Some(profile) = payload.pointer("/request/selection/interpretation_profile_code") {
            if !profile.is_null() && profile.as_str() != Some(&service.profile_code) {
                return Err(GenerationError::new(
                    GenerationErrorCode::SchemaValidationFailed,
                    "interpretation profile does not match service",
                ));
            }
        }
        Ok(())
    }

    pub fn validate_from_payload_profile_gate(
        service: &IntegrationService,
        payload: &Value,
    ) -> Result<(), GenerationError> {
        if !service.is_from_payload() {
            return Ok(());
        }
        let profile = payload
            .pointer("/product_context/interpretation_profile_code")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if profile == service.profile_code {
            return Ok(());
        }
        Err(GenerationError::with_details(
            GenerationErrorCode::SchemaValidationFailed,
            format!(
                "interpretation_profile_code must be '{}' for service {}",
                service.profile_code, service.service_code
            ),
            Value::Null,
        ))
    }

    pub fn validate_job(
        &self,
        body: &Value,
        service: &IntegrationService,
    ) -> Result<ValidatedIntegrationJob, GenerationError> {
        Self::validate_service_available(service)?;
        if body
            .get("contract_version")
            .and_then(Value::as_str)
            .is_none()
            && body.get("service_code").is_some()
            && body.get("payload").is_some()
        {
            return Err(GenerationError::new(
                GenerationErrorCode::SchemaValidationFailed,
                "job envelope migration required",
            ));
        }
        let envelope = self.validate_envelope(body)?;
        let envelope_service_code = envelope
            .get("service_code")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if envelope_service_code != service.service_code {
            return Err(GenerationError::with_details(
                GenerationErrorCode::InvalidInput,
                "service_code does not match catalogue service",
                Value::Null,
            ));
        }
        let payload = envelope
            .get("payload")
            .cloned()
            .unwrap_or_else(|| Value::Object(serde_json::Map::new()));
        self.validate_payload_contract(service, &payload)?;
        Self::validate_from_payload_profile_gate(service, &payload)?;

        Ok(ValidatedIntegrationJob {
            service_code: service.service_code.clone(),
            profile_code: service.profile_code.clone(),
            envelope: envelope.clone(),
            payload,
            user_language: envelope_string(&envelope, "user_language", "fr"),
            audience_level: envelope_string(&envelope, "audience_level", "beginner"),
        })
    }
}

impl Default for IntegrationJobValidator {
    fn default() -> Self {
        Self::new()
    }
}

fn envelope_string(envelope: &Value, key: &str, default: &str) -> String {
    envelope
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or(default)
        .to_string()
}

fn validate_structure(
    schema: &JSONSchema,
    value: &Value,
    message: &str,
) -> Result<(), GenerationError> {
    if schema.is_valid(value) {
        return Ok(());
    }
    // Schema diagnostics can contain the submitted value. Keep them out of responses.
    Err(GenerationError::new(
        GenerationErrorCode::InvalidInput,
        message,
    ))
}

fn compile_schema(schema: Value) -> JSONSchema {
    let mut options = JSONSchema::options();
    options.with_draft(Draft::Draft202012);
    options.should_validate_formats(true);
    for filename in [
        "location_common_v1.schema.json",
        "birth_input_common_v2.schema.json",
    ] {
        let document = load_schema(filename, resolve_contracts_dir("common"));
        let id = document["$id"].as_str().expect("common schema identifier");
        options.with_document(id.to_owned(), document);
    }
    options.compile(&schema).expect("local job schema compiles")
}

fn load_schema(filename: &str, dir: PathBuf) -> Value {
    let path = dir.join(filename);
    let raw = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read schema {}: {e}", path.display()));
    serde_json::from_str(&raw).expect("valid schema json")
}

fn contracts_llm_dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| resolve_contracts_dir("llm")).clone()
}

fn contracts_calculator_dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| resolve_contracts_dir("calculator"))
        .clone()
}

fn resolve_contracts_dir(subdir: &str) -> PathBuf {
    if let Ok(dir) = std::env::var("ASTRAL_LLM_CONTRACTS_DIR") {
        if subdir == "llm" {
            return PathBuf::from(dir);
        }
    }
    if let Ok(manifest) = std::env::var("CARGO_MANIFEST_DIR") {
        let candidate = PathBuf::from(manifest)
            .join("..")
            .join("..")
            .join("..")
            .join("contracts")
            .join(subdir);
        if candidate.is_dir() {
            return candidate;
        }
    }
    PathBuf::from("contracts").join(subdir)
}

pub fn service_not_found_error(service_code: &str) -> GenerationError {
    GenerationError::with_details(
        GenerationErrorCode::InvalidInput,
        format!("unknown service_code: {service_code}"),
        serde_json::json!({ "service_code": service_code }),
    )
}

pub fn service_not_listed_error(service: &IntegrationService) -> GenerationError {
    let _ = service;
    GenerationError::with_details(
        GenerationErrorCode::InvalidInput,
        "service is not available for job submission",
        Value::Null,
    )
}

pub fn matches_availability_filter(
    availability: ServiceAvailability,
    include_planned: bool,
) -> bool {
    availability.is_public_listed(include_planned)
}
