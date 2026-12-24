use astral_contracts::horoscope_service_descriptor;
use astral_llm_domain::{
    generation_request::AudienceLevel,
    integration::{CalculationMode, IntegrationService},
    GenerateReadingRequest, GenerateReadingResponse, GenerationError, GenerationErrorCode,
};
use serde_json::Value;
use uuid::Uuid;

use crate::core::calculator::{CalculatorPort, CalculatorReply};
use crate::generate_reading_use_case::{GenerateReadingUseCase, UseCaseOutput};
use crate::horoscope::{HoroscopeDailyNatalOrchestrator, HoroscopePeriodNatalOrchestrator};
use crate::integration_job_validator::ValidatedIntegrationJob;
use crate::simplified_reading::build_reading_request;

#[derive(Debug, Clone)]
pub struct UnifiedReadingResult {
    pub run_id: String,
    pub outcome: UnifiedReadingOutcome,
}

#[derive(Debug, Clone)]
pub enum UnifiedReadingOutcome {
    Reading {
        calculation: Option<Value>,
        reading: GenerateReadingResponse,
        reading_completeness: Option<String>,
        explanations: Option<Value>,
    },
    Json(Value),
    Progress(Value),
}

pub struct IntegrationJobExecutor<'a, C>
where
    C: CalculatorPort + ?Sized,
{
    calculator: &'a C,
    use_case: &'a GenerateReadingUseCase,
}

impl<'a, C> IntegrationJobExecutor<'a, C>
where
    C: CalculatorPort + ?Sized,
{
    pub fn new(calculator: &'a C, use_case: &'a GenerateReadingUseCase) -> Self {
        Self {
            calculator,
            use_case,
        }
    }

    pub async fn execute(
        &self,
        service: &IntegrationService,
        job: &ValidatedIntegrationJob,
        public_run_id: Option<&str>,
    ) -> Result<UnifiedReadingResult, GenerationError> {
        if !supports_integration_service(service) {
            return Err(GenerationError::with_details(
                GenerationErrorCode::InvalidInput,
                format!(
                    "orchestration not implemented for service: {}",
                    service.service_code
                ),
                Value::Null,
            ));
        }
        let run_id = resolve_run_id(public_run_id, !service.is_from_payload())?;
        if let Some(descriptor) = horoscope_service_descriptor(&service.service_code) {
            return Box::pin(self.run_horoscope_service(
                job,
                descriptor.contracts.public_request_contract,
                &run_id,
            ))
            .await;
        }

        if service.is_from_payload() {
            return Box::pin(self.run_from_payload(job, &run_id)).await;
        }

        match service.calculation_mode {
            CalculationMode::SimplifiedNatal => Box::pin(self.run_simplified(job, &run_id)).await,
            CalculationMode::FullNatal => Box::pin(self.run_full_natal(job, &run_id)).await,
            CalculationMode::None => Err(GenerationError::with_details(
                GenerationErrorCode::InvalidInput,
                format!(
                    "orchestration not implemented for service: {}",
                    service.service_code
                ),
                Value::Null,
            )),
        }
    }

    async fn run_horoscope_service(
        &self,
        job: &ValidatedIntegrationJob,
        public_request_contract: &str,
        run_id: &str,
    ) -> Result<UnifiedReadingResult, GenerationError> {
        let mut result = match public_request_contract {
            "horoscope_daily_natal_request_v3"
            | "horoscope_basic_daily_natal_request_v3"
            | "horoscope_premium_daily_local_request_v3" => {
                HoroscopeDailyNatalOrchestrator::execute(
                    &job.service_code,
                    self.calculator,
                    self.use_case,
                    &job.payload,
                    Some(run_id),
                )
                .await?
            }
            "horoscope_period_natal_request_v3" => {
                HoroscopePeriodNatalOrchestrator::execute(
                    &job.service_code,
                    self.calculator,
                    self.use_case,
                    &job.payload,
                    Some(run_id),
                )
                .await?
            }
            contract => {
                return Err(GenerationError::with_details(
                    GenerationErrorCode::InvalidInput,
                    format!("unsupported horoscope contract: {contract}"),
                    Value::Null,
                ));
            }
        };
        result["reading_status"] = serde_json::json!("available");
        Ok(UnifiedReadingResult {
            run_id: run_id.to_string(),
            outcome: UnifiedReadingOutcome::Json(result),
        })
    }

    async fn run_simplified(
        &self,
        job: &ValidatedIntegrationJob,
        run_id: &str,
    ) -> Result<UnifiedReadingResult, GenerationError> {
        crate::validate_simplified_calculation_request(&job.payload)?;
        let reply = self
            .calculator
            .calculate_simplified_natal(&job.payload)
            .await?;
        let calculation = match exact_calculation(reply, run_id)? {
            ExactCalculation::Ready(value) => value,
            ExactCalculation::Finished(result) => return Ok(result),
        };

        let audience = parse_audience_level(&job.audience_level);
        let mut reading_request =
            build_reading_request(&calculation, &job.user_language, audience)?;
        self.use_case.prepare_request(&mut reading_request)?;

        let run_id = run_id.to_string();
        let output = Box::pin(
            self.use_case
                .execute_with_audit(reading_request, run_id.clone()),
        )
        .await;

        Ok(build_unified_result(
            run_id,
            Some(calculation),
            output,
            None,
            None,
        ))
    }

    async fn run_from_payload(
        &self,
        job: &ValidatedIntegrationJob,
        run_id: &str,
    ) -> Result<UnifiedReadingResult, GenerationError> {
        let mut reading_request: GenerateReadingRequest =
            serde_json::from_value(job.payload.clone()).map_err(|_| {
                GenerationError::with_details(
                    GenerationErrorCode::InvalidInput,
                    "invalid generate_reading_request payload",
                    Value::Null,
                )
            })?;
        self.use_case.prepare_request(&mut reading_request)?;

        let run_id = run_id.to_string();
        let (output, explanations) = Box::pin(
            self.use_case
                .execute_with_natal_explanations(reading_request, run_id.clone()),
        )
        .await;

        Ok(build_unified_result(
            run_id,
            None,
            output,
            None,
            explanations,
        ))
    }

    async fn run_full_natal(
        &self,
        job: &ValidatedIntegrationJob,
        run_id: &str,
    ) -> Result<UnifiedReadingResult, GenerationError> {
        let reply = self.calculator.calculate_natal(&job.payload).await?;
        let calculation = match exact_calculation(reply, run_id)? {
            ExactCalculation::Ready(value) => value,
            ExactCalculation::Finished(result) => return Ok(result),
        };
        crate::engine_reading::validate_engine_response(&calculation)?;

        let audience = parse_audience_level(&job.audience_level);
        let mut reading_request = crate::engine_reading::build_reading_request_from_engine(
            &calculation,
            &job.profile_code,
            &job.user_language,
            audience,
            None,
            None,
        )?;
        self.use_case.prepare_request(&mut reading_request)?;

        let run_id = run_id.to_string();
        let (output, explanations) = Box::pin(
            self.use_case
                .execute_with_natal_explanations(reading_request, run_id.clone()),
        )
        .await;

        Ok(build_unified_result(
            run_id,
            Some(calculation),
            output,
            Some("full".into()),
            explanations,
        ))
    }
}

pub fn supports_integration_service(service: &IntegrationService) -> bool {
    if !crate::integration_job_validator::supports_service_contract(service) {
        return false;
    }
    if horoscope_service_descriptor(&service.service_code).is_some() {
        return true;
    }
    if service.is_from_payload() {
        return service.payload_contract == "generate_reading_request_v1"
            && matches_orchestration(service, &["interpretation_only", "llm_only"]);
    }
    match service.calculation_mode {
        CalculationMode::SimplifiedNatal => {
            matches_orchestration(
                service,
                &[
                    "unified_from_birth",
                    "calculator_then_llm",
                    "legacy_unified",
                ],
            ) && service.payload_contract == "astro_simplified_natal_request_v2"
        }
        CalculationMode::FullNatal => {
            matches_orchestration(
                service,
                &[
                    "unified_from_birth",
                    "calculator_then_llm",
                    "legacy_unified",
                ],
            ) && service.payload_contract == "astro_engine_request_v2"
        }
        CalculationMode::None => false,
    }
}

fn matches_orchestration(service: &IntegrationService, accepted_raw_modes: &[&str]) -> bool {
    accepted_raw_modes.contains(&service.orchestration_mode.as_str())
}

enum ExactCalculation {
    Ready(Value),
    Finished(UnifiedReadingResult),
}

fn resolve_run_id(provided: Option<&str>, protected: bool) -> Result<String, GenerationError> {
    match provided.filter(|id| !id.is_empty()) {
        Some(id) => Ok(id.to_string()),
        None if !protected => Ok(Uuid::new_v4().to_string()),
        None => Err(GenerationError::new(
            GenerationErrorCode::InvalidInput,
            "reserved generation identifier required",
        )),
    }
}

fn exact_calculation(
    reply: CalculatorReply,
    run_id: &str,
) -> Result<ExactCalculation, GenerationError> {
    match reply {
        CalculatorReply::Progress { cursor, total } if cursor > 0 && cursor < total => {
            Ok(ExactCalculation::Finished(UnifiedReadingResult {
                run_id: run_id.into(),
                outcome: UnifiedReadingOutcome::Progress(
                    serde_json::json!({"cursor": cursor, "total": total}),
                ),
            }))
        }
        CalculatorReply::Progress { .. } => Err(GenerationError::new(
            GenerationErrorCode::ProviderUnavailable,
            "invalid calculation progress",
        )),
        CalculatorReply::Complete(calculation) if calculation["status"] == "complete" => {
            Ok(ExactCalculation::Finished(UnifiedReadingResult {
                run_id: run_id.into(),
                outcome: UnifiedReadingOutcome::Json(serde_json::json!({
                    "calculation": calculation, "reading_status": "unavailable", "reading": null
                })),
            }))
        }
        CalculatorReply::Complete(calculation) => Ok(ExactCalculation::Ready(calculation)),
    }
}

fn build_unified_result(
    run_id: String,
    calculation: Option<Value>,
    output: UseCaseOutput,
    reading_completeness: Option<String>,
    explanations: Option<Value>,
) -> UnifiedReadingResult {
    UnifiedReadingResult {
        run_id,
        outcome: UnifiedReadingOutcome::Reading {
            calculation,
            reading: output.response,
            reading_completeness,
            explanations,
        },
    }
}

fn parse_audience_level(raw: &str) -> AudienceLevel {
    match raw {
        "intermediate" => AudienceLevel::Intermediate,
        "expert" => AudienceLevel::Expert,
        _ => AudienceLevel::Beginner,
    }
}
