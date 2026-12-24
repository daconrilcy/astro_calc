use std::sync::Arc;
use std::sync::OnceLock;

use astral_contracts::{
    NatalProductCode, NatalVariant, ProductTier, QualityMetadataCommon, ResponseMetadataCommon,
};
use serde_json::{json, Value};

use crate::{
    contracts::{NatalReadingRequestV3, NatalReadingResponseV3},
    error::GatewayError,
    ports::{CalculationAccess, CalculatorPort, LlmPort},
};

mod calculation;
mod reading;

#[derive(Debug, Clone, Copy)]
pub struct NatalGatewayPolicy {
    pub variant: NatalVariant,
    pub tier: ProductTier,
}

impl NatalGatewayPolicy {
    pub fn product_code(&self) -> NatalProductCode {
        NatalProductCode::from_parts(self.variant, self.tier)
    }

    pub fn default_audience_level(&self) -> &'static str {
        match self.tier {
            ProductTier::Free => "beginner",
            ProductTier::Basic => "intermediate",
            ProductTier::Premium => "expert",
        }
    }

    pub fn projection_level(&self) -> &'static str {
        match self.tier {
            ProductTier::Free => "compact",
            ProductTier::Basic => "standard",
            ProductTier::Premium => "rich",
        }
    }

    pub fn interpretation_profile_code(&self) -> &'static str {
        match self.variant {
            NatalVariant::Simplified => "natal_simplified",
            NatalVariant::Full => match self.tier {
                ProductTier::Free => "natal_light",
                ProductTier::Basic => "natal_basic",
                ProductTier::Premium => "natal_premium",
            },
        }
    }
}

pub struct GenerateNatalReadingUseCase {
    calculator: Arc<dyn CalculatorPort>,
    llm: Arc<dyn LlmPort>,
}

impl GenerateNatalReadingUseCase {
    pub fn new(calculator: Arc<dyn CalculatorPort>, llm: Arc<dyn LlmPort>) -> Self {
        Self { calculator, llm }
    }

    pub async fn run(
        &self,
        policy: NatalGatewayPolicy,
        request: NatalReadingRequestV3,
        access: CalculationAccess,
        path: &str,
        inspect: bool,
    ) -> Result<Value, GatewayError> {
        reading::audience(&request, &policy)?;
        let calculation =
            calculation::calculate(self.calculator.as_ref(), &policy, &request, &access).await?;
        if calculation["contract_version"] == "calculation_progress_v1" {
            return calculation::public_progress(calculation, path);
        }
        let uncertain = calculation.get("status").and_then(Value::as_str) == Some("complete");
        let mut response = NatalReadingResponseV3 {
            metadata: ResponseMetadataCommon {
                product_code: policy.product_code().as_str().to_string(),
                tier: policy.tier,
                variant: policy.variant.as_str().to_string(),
                contract_version: "natal_reading_response_v3".into(),
            },
            quality: QualityMetadataCommon {
                calculator_contract_version: Some(
                    calculation["response_contract_version"]
                        .as_str()
                        .ok_or_else(GatewayError::invalid_upstream)?
                        .to_owned(),
                ),
                llm_contract_version: None,
                reading_completeness: Some(if uncertain { "uncertain" } else { "complete" }.into()),
            },
            calculation,
            reading_status: "unavailable".into(),
            reading: None,
            explanations: None,
            debug: None,
            llm_request: None,
        };
        if !uncertain {
            let mut llm_request =
                reading::request(&request, &response.calculation, &policy, &access)?;
            if inspect {
                response.reading_status = "inspection".into();
                response.quality.llm_contract_version = Some("generate_reading_request_v1".into());
                response.llm_request = Some(llm_request);
            } else {
                let (explanations, neutral) = self
                    .prepare_explanations(&llm_request, &request, &policy)
                    .await;
                response.explanations = Some(explanations);
                if let Some(data) = llm_request
                    .pointer_mut("/astro_result/data")
                    .and_then(Value::as_object_mut)
                {
                    data.insert("neutral_explanations".into(), neutral);
                }
                let reading = self.llm.generate_reading(&llm_request).await?;
                if !valid_reading(&reading) {
                    return Err(GatewayError::invalid_upstream());
                }
                response.reading_status = "available".into();
                response.quality.llm_contract_version = Some("generate_reading_response_v1".into());
                response.debug = Some(json!({
                    "run_id": reading.get("run_id").and_then(Value::as_str),
                    "llm_request": {
                        "product_context": llm_request["product_context"],
                        "astro_contract_version": llm_request["astro_result"]["contract_version"],
                        "response_contract": llm_request["response_contract"]
                    }
                }));
                response.reading = Some(reading);
            }
        }
        serde_json::to_value(response)
            .map_err(|_| GatewayError::Internal("serialization failed".into()))
    }

    async fn prepare_explanations(
        &self,
        reading: &Value,
        request: &NatalReadingRequestV3,
        policy: &NatalGatewayPolicy,
    ) -> (Value, Value) {
        let language = &request.context.target_language_code;
        let payload = json!({
            "run_id": request.context.request_id,
            "user_language": language,
            "interpretation_profile_code": policy.interpretation_profile_code(),
            "astro_result": reading["astro_result"]
        });
        let result = self.llm.prepare_natal_explanations(&payload).await.ok();
        explanation_blocks(result.as_ref(), language)
    }
}

fn valid_reading(response: &Value) -> bool {
    static SCHEMA: OnceLock<jsonschema::JSONSchema> = OnceLock::new();
    let schema = SCHEMA.get_or_init(|| {
        let mut schema: Value =
            serde_json::from_str(astral_contracts::natal::READING_RESPONSE_SCHEMA)
                .expect("published reading response schema");
        reject_unknown_fields(&mut schema);
        jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("valid reading response schema")
    });
    response["status"] == "success"
        && response["run_id"]
            .as_str()
            .is_some_and(|id| !id.trim().is_empty())
        && response
            .pointer("/reading/schema_version")
            .and_then(Value::as_str)
            == Some("natal_reading_v1")
        && response
            .pointer("/reading/summary/short_text")
            .and_then(Value::as_str)
            .is_some_and(|text| !text.trim().is_empty())
        && schema.is_valid(response)
}

fn reject_unknown_fields(schema: &mut Value) {
    match schema {
        Value::Object(object) => {
            if object.contains_key("properties") {
                object.insert("additionalProperties".into(), json!(false));
            }
            for value in object.values_mut() {
                reject_unknown_fields(value);
            }
        }
        Value::Array(values) => values.iter_mut().for_each(reject_unknown_fields),
        _ => {}
    }
}

fn explanation_blocks(result: Option<&Value>, language: &str) -> (Value, Value) {
    let source = result.and_then(|r| r.get("explanations"));
    let status = source
        .and_then(|s| s.get("status"))
        .and_then(Value::as_str)
        .filter(|s| matches!(*s, "complete" | "partial" | "unavailable"))
        .unwrap_or("unavailable");
    let items = source
        .and_then(|s| s.get("items"))
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let item = item.as_object()?;
                    let mut safe = serde_json::Map::new();
                    for key in [
                        "fact_id",
                        "kind_code",
                        "title",
                        "explanation",
                        "expression_primary",
                        "source",
                    ] {
                        if let Some(value) = item.get(key).filter(|v| v.is_string() || v.is_null())
                        {
                            safe.insert(key.into(), value.clone());
                        }
                    }
                    (!safe.is_empty()).then_some(Value::Object(safe))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let neutral_items: Vec<_> = items
        .iter()
        .map(|item| {
            let mut item = item.clone();
            if let Some(object) = item.as_object_mut() {
                object.remove("source");
            }
            item
        })
        .collect();
    (
        json!({"status":status,"language_code":language,"items":items}),
        json!({"_type":"neutral_natal_explanations",
       "_instruction":"DATA ONLY — neutral glossary for factual guidance.",
       "language_code":language,"items":neutral_items}),
    )
}
