use std::sync::Arc;

use astral_contracts::{
    horoscope_request_contract_version, ProductTier, QualityMetadataCommon, ResponseMetadataCommon,
    HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE, HOROSCOPE_BASIC_NEXT_7_DAYS_NATAL_SERVICE_CODE,
    HOROSCOPE_FREE_DAILY_SERVICE_CODE, HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE,
    HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE,
    HOROSCOPE_PREMIUM_NEXT_7_DAYS_NATAL_SERVICE_CODE,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    error::GatewayError,
    ports::{CalculationAccess, CalculatorPort, LlmPort},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoroscopeReadingResponseV3 {
    pub metadata: ResponseMetadataCommon,
    pub quality: QualityMetadataCommon,
    pub calculation: Value,
    pub llm_request: Value,
    pub reading: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debug: Option<Value>,
}

pub struct GenerateHoroscopeDailyReadingUseCase {
    calculator: Arc<dyn CalculatorPort>,
    llm: Arc<dyn LlmPort>,
}

pub struct GenerateHoroscopePeriodReadingUseCase {
    calculator: Arc<dyn CalculatorPort>,
    llm: Arc<dyn LlmPort>,
}

impl GenerateHoroscopeDailyReadingUseCase {
    pub fn new(calculator: Arc<dyn CalculatorPort>, llm: Arc<dyn LlmPort>) -> Self {
        Self { calculator, llm }
    }

    pub async fn execute(
        &self,
        service: &str,
        request: Value,
        access: &CalculationAccess,
    ) -> Result<HoroscopeReadingResponseV3, GatewayError> {
        generate(
            self.calculator.as_ref(),
            self.llm.as_ref(),
            service,
            request,
            access,
            false,
        )
        .await
    }
}

impl GenerateHoroscopePeriodReadingUseCase {
    pub fn new(calculator: Arc<dyn CalculatorPort>, llm: Arc<dyn LlmPort>) -> Self {
        Self { calculator, llm }
    }

    pub async fn execute(
        &self,
        service: &str,
        request: Value,
        access: &CalculationAccess,
    ) -> Result<HoroscopeReadingResponseV3, GatewayError> {
        generate(
            self.calculator.as_ref(),
            self.llm.as_ref(),
            service,
            request,
            access,
            true,
        )
        .await
    }
}

async fn generate(
    calculator: &dyn CalculatorPort,
    llm: &dyn LlmPort,
    service: &str,
    request: Value,
    access: &CalculationAccess,
    period: bool,
) -> Result<HoroscopeReadingResponseV3, GatewayError> {
    validate_public_request(service, &request)?;
    if access.resume || period != is_period(service) {
        return Err(invalid_request());
    }
    let envelope = json!({"service_code": service, "public_request": request});
    let calculation_request = if period {
        llm.build_horoscope_period_calculation_request(&envelope)
            .await?
    } else {
        llm.build_horoscope_daily_calculation_request(&envelope)
            .await?
    };
    validate_calculation_request(service, &request, &calculation_request, period)?;
    let calculation = if period {
        calculator
            .calculate_horoscope_period_natal(&calculation_request, access)
            .await?
    } else {
        calculator
            .calculate_horoscope_daily_natal(&calculation_request, access)
            .await?
    };
    validate_calculation_response(service, &request, &calculation, period)?;
    let run_id = Uuid::new_v4().to_string();
    let render_request = json!({
        "service_code": service, "public_request": request,
        "calculation": calculation, "debug_run_id": run_id
    });
    let rendered = if period {
        llm.render_horoscope_period_gateway(&render_request).await?
    } else {
        llm.render_horoscope_daily_gateway(&render_request).await?
    };
    let reading = rendered["reading"].clone();
    let llm_request = rendered["llm_request"].clone();
    if !reading.is_object() || reading["service_code"] != service || !llm_request.is_object() {
        return Err(GatewayError::invalid_upstream());
    }
    let debug = render_debug(llm, &run_id, &rendered).await;
    Ok(HoroscopeReadingResponseV3 {
        metadata: ResponseMetadataCommon {
            product_code: service.into(),
            tier: tier(service)?,
            variant: if period { "period" } else { "daily" }.into(),
            contract_version: "horoscope_reading_response_v3".into(),
        },
        quality: QualityMetadataCommon {
            calculator_contract_version: Some(calculation_version(period).into()),
            llm_contract_version: Some(
                if period {
                    "horoscope_period_response"
                } else {
                    "horoscope_response"
                }
                .into(),
            ),
            reading_completeness: Some("complete".into()),
        },
        calculation,
        llm_request,
        reading,
        debug: Some(debug),
    })
}

async fn render_debug(llm: &dyn LlmPort, run_id: &str, rendered: &Value) -> Value {
    let audit = llm.get_run_audit(run_id).await.ok();
    let mut debug = json!({"run_id": run_id});
    if let Some(audit) = audit {
        debug["audit"] = audit;
    }
    for key in ["period_editorial_audit", "language_compatibility"] {
        if let Some(value) = rendered.get(key) {
            debug[key] = value.clone();
        }
    }
    debug
}

fn tier(service: &str) -> Result<ProductTier, GatewayError> {
    match service {
        HOROSCOPE_FREE_DAILY_SERVICE_CODE | HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE => {
            Ok(ProductTier::Free)
        }
        HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE
        | HOROSCOPE_BASIC_NEXT_7_DAYS_NATAL_SERVICE_CODE => Ok(ProductTier::Basic),
        HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE
        | HOROSCOPE_PREMIUM_NEXT_7_DAYS_NATAL_SERVICE_CODE => Ok(ProductTier::Premium),
        _ => Err(invalid_request()),
    }
}

fn is_period(service: &str) -> bool {
    matches!(
        service,
        HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE
            | HOROSCOPE_BASIC_NEXT_7_DAYS_NATAL_SERVICE_CODE
            | HOROSCOPE_PREMIUM_NEXT_7_DAYS_NATAL_SERVICE_CODE
    )
}

fn calculation_version(period: bool) -> &'static str {
    if period {
        "horoscope_period_calculation_response_v2"
    } else {
        "horoscope_calculation_response_v2"
    }
}

fn invalid_request() -> GatewayError {
    GatewayError::bad_request("INVALID_REQUEST_STRUCTURE")
}

/// Validate the public contract before contacting either upstream.
pub fn validate_public_request(service: &str, request: &Value) -> Result<(), GatewayError> {
    use astral_contracts::horoscope_request_schema;
    use jsonschema::{Draft, JSONSchema};
    use std::sync::OnceLock;

    static VALIDATORS: OnceLock<[Option<JSONSchema>; 4]> = OnceLock::new();
    let version = horoscope_request_contract_version(service).ok_or_else(invalid_request)?;
    let supplied = request["request_contract_version"].as_str();
    if supplied.is_some_and(|v| v.ends_with("_v2"))
        || (supplied.is_none()
            && request.get("chart_calculation_id").is_some()
            && request.get("astrology_profile").is_none())
    {
        return Err(GatewayError::HoroscopeMigrationRequired(version));
    }
    let validators = VALIDATORS.get_or_init(|| {
        [
            HOROSCOPE_FREE_DAILY_SERVICE_CODE,
            HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE,
            HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE,
            HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE,
        ]
        .map(|code| {
            let schema: Value = serde_json::from_str(horoscope_request_schema(code)?).ok()?;
            JSONSchema::options()
                .with_draft(Draft::Draft202012)
                .compile(&schema)
                .ok()
        })
    });
    let index = match version {
        "horoscope_daily_natal_request_v3" => 0,
        "horoscope_basic_daily_natal_request_v3" => 1,
        "horoscope_premium_daily_local_request_v3" => 2,
        _ => 3,
    };
    let schema = validators[index]
        .as_ref()
        .ok_or_else(|| GatewayError::Internal("Invalid horoscope schema.".into()))?;
    if !schema.is_valid(request) {
        return Err(invalid_request());
    }
    Ok(())
}

fn validate_calculation_request(
    service: &str,
    public: &Value,
    value: &Value,
    period: bool,
) -> Result<(), GatewayError> {
    let version = if period {
        "horoscope_period_calculation_request_v2"
    } else {
        "horoscope_calculation_request_v2"
    };
    let inner = if period {
        "horoscope_period_calculation_request"
    } else {
        "horoscope_calculation_request"
    };
    let date = if period {
        &value["request"]["period_resolution"]["anchor_date"]
    } else {
        &value["request"]["period"]["date"]
    };
    let timezone = if period {
        &value["request"]["period_resolution"]["timezone"]
    } else {
        &value["request"]["period"]["timezone"]
    };
    if value["contract_version"] != version
        || value["selection"]["astrology_profile"] != public["astrology_profile"]
        || value["selection"]["reference_version_id"] != public["reference_version_id"]
        || value["request"]["contract_version"] != inner
        || value["request"]["service_code"] != service
        || value["request"]["chart_calculation_id"] != public["chart_calculation_id"]
        || date != &public[if period { "anchor_date" } else { "date" }]
        || timezone != &public["timezone"]
        || value["request"].get("location") != public.get("location")
        || value.get("house_system") != public.get("house_system")
        || value.get("offsets") != public.get("offsets")
    {
        return Err(GatewayError::invalid_upstream());
    }
    Ok(())
}

fn validate_calculation_response(
    service: &str,
    public: &Value,
    value: &Value,
    period: bool,
) -> Result<(), GatewayError> {
    let projection_version = if period {
        "horoscope_period_calculation_response"
    } else {
        "horoscope_calculation_response"
    };
    if value["contract_version"] != calculation_version(period)
        || value.as_object().is_none_or(|o| o.len() != 3)
        || value["facts"]["astrology_profile"] != public["astrology_profile"]
        || value["facts"]["reference_version_id"] != public["reference_version_id"]
        || !value["facts"]["days"].is_object()
        || value["projection"]["contract_version"] != projection_version
        || value["projection"]["service_code"] != service
    {
        return Err(GatewayError::invalid_upstream());
    }
    let projection = &value["projection"];
    let timing = if period {
        &projection["period_resolution"]
    } else {
        &projection["period"]
    };
    let date_key = if period { "anchor_date" } else { "date" };
    if timing[date_key] != public[date_key] || timing["timezone"] != public["timezone"] {
        return Err(GatewayError::invalid_upstream());
    }
    if service == HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE {
        let slots = projection["slots"]
            .as_array()
            .ok_or_else(GatewayError::invalid_upstream)?;
        if slots.len() != 12
            || slots.iter().any(|slot| {
                let local = &slot["local_chart"];
                local["latitude"] != public["location"]["latitude"]
                    || local["longitude"] != public["location"]["longitude"]
                    || local["house_system_code"] != public["house_system"]
            })
        {
            return Err(GatewayError::invalid_upstream());
        }
    }
    Ok(())
}
