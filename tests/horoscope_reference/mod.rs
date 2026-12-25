use crate::reference_transport as transport;
mod aggregate;
mod period_prose;
mod persistence;

use crate::llm_reference_support::{service, test_catalog};
use astral_llm_application::{
    build_provider_map,
    core::calculator::{CalculatorPort, CalculatorReply},
    horoscope::{
        build_calculation_request_for_service, build_period_calculation_request_for_service,
        build_period_writer_request, daily_response_provider_schema, fake_period_writer_response,
        period_response_provider_schema, postprocess_period_provider_response,
        validate_horoscope_calculation, validate_period_public_request_for_service,
        validate_period_response_quality_gates, validate_public_request_for_service,
    },
    GenerateReadingUseCase, IntegrationJobExecutor, ModelCapabilityRegistry, PromptCompiler,
    ProviderCircuitBreaker, ProviderRouter, ResponseValidator, SchemaRegistry,
    UnifiedReadingOutcome, ValidatedIntegrationJob,
};
use astral_llm_domain::{
    integration::CalculationMode, provider::ProviderKind, EngineDefaults, FallbackPolicy,
    GenerationError, PrivacyPolicy, SafetyMode, ServiceLimits,
};
use astral_llm_providers::{LlmProvider, PromptRole, ProviderGenerationRequest};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use transport::LocalMistral;

struct HoroscopeCalculator {
    calls: Mutex<Vec<(&'static str, Value)>>,
}

fn synthetic_calculation(envelope: &Value, daily: bool) -> Value {
    let input = &envelope["request"];
    let mut projection = input.clone();
    projection
        .as_object_mut()
        .unwrap()
        .remove("chart_calculation_id");
    let items = if daily {
        input["slots"].as_array().unwrap().clone()
    } else {
        input["scan_plan"]["snapshots"].as_array().unwrap().clone()
    };
    let mut days = json!({});
    let mut slots = Vec::new();
    let mut keys = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let date = if daily {
            input["period"]["date"].as_str().unwrap()
        } else {
            item["date"].as_str().unwrap()
        };
        let utc = if daily {
            let time = item["reference_local_time"].as_str().unwrap();
            let local =
                chrono::NaiveDateTime::parse_from_str(&format!("{date} {time}"), "%Y-%m-%d %H:%M")
                    .unwrap();
            (local - chrono::Duration::hours(2)).and_utc().to_rfc3339()
        } else {
            item["reference_datetime_utc"].as_str().unwrap().to_string()
        };
        let slot_key = if daily {
            item["slot_code"].as_str().unwrap()
        } else {
            item["snapshot_key"].as_str().unwrap()
        };
        let object = ["moon", "mars", "venus"][index % 3];
        let evidence_key = format!("{utc}:1:1:2");
        let position = json!({"position": {"chart_object_id": 1, "object_code": object, "sign_code": "virgo"}, "natal_house_number": 6});
        let target = json!({"position": {"chart_object_id": 2, "object_code": "moon"}, "natal_house_number": 6});
        let aspect = json!({"source_id": 1, "target_id": 2, "aspect_id": 1, "orb_deg": 1.0, "limit_deg": 5.0, "profile_id": 1, "reference_version_id": 2});
        days[date][&utc][slot_key] = json!({
            "key": slot_key, "date": date, "instant_utc": utc,
            "positions": [position], "natal_targets": [target],
            "natal_transits": [aspect], "sky_aspects": []
        });
        let mut slot = item.clone();
        slot["reference_datetime_utc"] = json!(utc);
        slot["sky_snapshot"] = json!({"visible_objects": [object], "source": "profiled_transit", "reference_datetime_utc": utc});
        slot["natal_house_activations"] = json!([{"object": object, "house": 6}]);
        slot["moon_context"] = if object == "moon" {
            json!({"moon_sign": "virgo", "natal_house": 6, "source": "profiled_transit"})
        } else {
            json!({})
        };
        slot["current_sky_aspects"] = json!([]);
        slot["transits_to_natal"] = json!([{
            "evidence_key": evidence_key, "fact_type": "transit_to_natal",
            "source": "profiled_transit", "transiting_object": object,
            "natal_target": "natal_moon", "natal_house": 6, "aspect": "conjunction", "orb_deg": 1.0
        }]);
        keys.push(json!(evidence_key));
        slots.push(slot);
    }
    projection["contract_version"] = json!(if daily {
        "horoscope_calculation_response"
    } else {
        "horoscope_period_calculation_response"
    });
    projection[if daily { "slots" } else { "snapshots" }] = json!(slots);
    projection["evidence_keys"] = json!(keys);
    json!({
        "contract_version": if daily { "horoscope_calculation_response_v2" } else { "horoscope_period_calculation_response_v2" },
        "facts": {"astrology_profile": "traditional", "reference_version_id": 2, "profile_id": 1,
            "aspect_codes": {"1": "conjunction"}, "days": days},
        "projection": projection
    })
}

impl CalculatorPort for HoroscopeCalculator {
    async fn calculate_simplified_natal(
        &self,
        _: &Value,
    ) -> Result<CalculatorReply, GenerationError> {
        panic!("unexpected simplified calculation")
    }

    async fn calculate_natal(&self, _: &Value) -> Result<CalculatorReply, GenerationError> {
        panic!("unexpected full calculation")
    }

    async fn calculate_horoscope_daily_natal(
        &self,
        request: &Value,
    ) -> Result<Value, GenerationError> {
        self.calls.lock().unwrap().push(("daily", request.clone()));
        Ok(synthetic_calculation(request, true))
    }

    async fn calculate_horoscope_period_natal(
        &self,
        request: &Value,
    ) -> Result<Value, GenerationError> {
        self.calls.lock().unwrap().push(("period", request.clone()));
        Ok(synthetic_calculation(request, false))
    }
}

fn fixture(path: &str) -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join(path);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn use_case(
    local: &LocalMistral,
    synthetic_capability: bool,
    persistence: Arc<persistence::CapturePersistence>,
) -> GenerateReadingUseCase {
    let mut registry = ModelCapabilityRegistry::bootstrap_dev_fallback();
    if synthetic_capability {
        let mut capability = registry
            .require(&ProviderKind::Mistral, "mistral-large-latest")
            .unwrap()
            .clone();
        capability.supports_reasoning_effort = true;
        registry.register(capability);
    }
    let router = ProviderRouter::new(
        build_provider_map(vec![local.provider.clone()]),
        FallbackPolicy::disabled(),
        Arc::new(registry),
        PrivacyPolicy::default(),
        Arc::new(ProviderCircuitBreaker::new(5, 60)),
        Some(persistence.clone()),
    );
    GenerateReadingUseCase::new(
        router,
        PromptCompiler::new(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../prompts")),
        ResponseValidator::new(Arc::new(SchemaRegistry::new())),
        EngineDefaults {
            provider: ProviderKind::Mistral,
            model: "mistral-large-latest".into(),
        },
        ServiceLimits::default(),
        test_catalog(),
        PrivacyPolicy::default(),
        true,
        Some(persistence),
    )
}

fn expected_body(request: &ProviderGenerationRequest) -> Value {
    let messages = request
        .messages
        .iter()
        .map(|message| {
            let role = match message.role {
                PromptRole::System | PromptRole::Developer => "system",
                PromptRole::User => "user",
                PromptRole::Assistant => "assistant",
            };
            json!({"role": role, "content": message.content})
        })
        .collect::<Vec<_>>();
    let mut body = json!({
        "model": request.model, "messages": messages,
        "response_format": {
            "type": "json_schema",
            "json_schema": {
                "name": "structured_reading", "strict": true,
                "schema": request.structured_schema.as_ref().unwrap()
            }
        }
    });
    if let Some(temperature) = request.temperature {
        body["temperature"] = json!(temperature);
    }
    if let Some(tokens) = request.max_output_tokens {
        body["max_tokens"] = json!(tokens);
    }
    if request.safety_mode == SafetyMode::PlatformAndNative {
        body["safe_prompt"] = json!(true);
    }
    body
}

fn check_transport(local: &LocalMistral, steps: &[&str], writer_request: &Value, daily: bool) {
    let requests = local.provider.requests.lock().unwrap();
    let bodies = local.bodies.lock().unwrap();
    assert_eq!(requests.len(), steps.len());
    assert_eq!(bodies.len(), steps.len());
    let schema = expected_schema(daily);
    let compiled = if daily {
        daily_response_provider_schema(writer_request).unwrap()
    } else {
        period_response_provider_schema(writer_request).unwrap()
    };
    assert_eq!(compiled, schema);
    for (index, ((request, body), step)) in
        requests.iter().zip(bodies.iter()).zip(steps).enumerate()
    {
        check_attempt(request, body, &schema, writer_request, step, index);
    }
}

fn expected_schema(daily: bool) -> Value {
    let frozen = if daily {
        include_str!("daily_schema.json")
    } else {
        include_str!("period_schema.json")
    };
    serde_json::from_str(frozen).unwrap()
}
fn check_attempt(
    request: &ProviderGenerationRequest,
    body: &Value,
    schema: &Value,
    writer_request: &Value,
    step: &str,
    index: usize,
) {
    assert_eq!(request.metadata.prompt_trace_step.as_deref(), Some(step));
    assert_eq!(request.model, "mistral-large-latest");
    assert_eq!(request.structured_schema.as_ref(), Some(schema));
    check_messages(request, writer_request, index);
    check_options(request, step);
    assert_eq!(body, &expected_body(request), "attempt {index}");
    assert!(body.get("safe_prompt").is_none());
    assert_eq!(&body["response_format"]["json_schema"]["schema"], schema);
    assert!(schema.get("type").is_some());
    assert!(schema.get("json_schema").is_none());
}

fn check_persistence(capture: &persistence::CapturePersistence, expected: &[&str]) {
    let steps = capture.steps.lock().unwrap();
    assert_eq!(steps.len(), expected.len());
    for (step, name) in steps.iter().zip(expected) {
        assert_eq!(&step.step_type, name);
        assert_eq!(step.provider, "mistral");
        assert_eq!(step.model, "mistral-large-latest");
        assert_eq!(step.input_tokens, Some(100));
        assert_eq!(step.output_tokens, Some(200));
        let usage = step.token_usage.as_ref().unwrap();
        assert_eq!(
            usage.tokens_for(astral_llm_domain::TokenUsageType::Input),
            Some(100)
        );
        assert_eq!(
            usage.tokens_for(astral_llm_domain::TokenUsageType::Output),
            Some(200)
        );
    }
    let runs = capture.runs.lock().unwrap();
    let final_run = runs.last().unwrap();
    assert_eq!(final_run.token_input, Some(100 * expected.len() as i32));
    assert_eq!(final_run.token_output, Some(200 * expected.len() as i32));
    let traces = capture.traces.lock().unwrap();
    assert_eq!(traces.len(), expected.len());
    for (trace, name) in traces.iter().zip(expected) {
        assert_eq!(trace.step_type.as_deref(), Some(*name));
    }
}

fn check_messages(request: &ProviderGenerationRequest, writer_request: &Value, index: usize) {
    assert_eq!(request.messages.len(), 2);
    assert!(matches!(request.messages[0].role, PromptRole::System));
    assert!(matches!(request.messages[1].role, PromptRole::User));
    assert!(!request.messages[0].content.is_empty());
    assert!(!request.messages[1].content.is_empty());
    if index == 0 {
        assert!(request.messages[1]
            .content
            .contains(&writer_request.to_string()));
    }
}

fn check_options(request: &ProviderGenerationRequest, step: &str) {
    assert_eq!(request.safety_mode, SafetyMode::PlatformRulesOnly);
    assert_eq!(
        request.reasoning_effort,
        Some(astral_llm_domain::ReasoningEffort::Minimal)
    );
    let expected_temperature = match step {
        "horoscope_daily_writer" => 0.4,
        "horoscope_daily_json_repair" => 0.1,
        "horoscope_period_writer" => 0.55,
        "horoscope_period_quality_retry" => 0.2,
        _ => panic!("unexpected step"),
    };
    assert_eq!(request.temperature, Some(expected_temperature));
}

async fn check_mistral_schema_levels(local: &LocalMistral) {
    let request = local.provider.requests.lock().unwrap()[0].clone();
    let registry = ModelCapabilityRegistry::bootstrap_dev_fallback();
    let capability = registry
        .require(&ProviderKind::Mistral, "mistral-large-latest")
        .unwrap();
    let canonical = request.structured_schema.clone().unwrap();
    let wrapped =
        astral_llm_application::ProviderSchemaCompiler::compile(&canonical, capability).unwrap();
    assert_eq!(
        wrapped,
        json!({
            "type": "json_schema",
            "json_schema": {"name": "structured_reading", "strict": true, "schema": canonical}
        })
    );
    let server = LocalMistral::new(vec!["{}".into(), "{}".into()]);
    for (schema, safety) in [
        (canonical.clone(), SafetyMode::PlatformRulesOnly),
        (wrapped.clone(), SafetyMode::PlatformAndNative),
    ] {
        let mut request = request.clone();
        request.structured_schema = Some(schema);
        request.safety_mode = safety;
        server.provider.generate(request).await.unwrap();
    }
    let bodies = server.bodies.lock().unwrap();
    assert_eq!(bodies.len(), 2);
    assert_eq!(
        bodies[0]["response_format"]["json_schema"]["schema"],
        canonical
    );
    assert!(bodies[0].get("safe_prompt").is_none());
    assert_eq!(
        bodies[1]["response_format"]["json_schema"]["schema"],
        wrapped
    );
    assert_eq!(bodies[1]["safe_prompt"], true);
}

struct Case {
    code: &'static str,
    envelope: Value,
    calculation: Value,
    responses: Vec<String>,
}

fn prepare_case(daily: bool, repair: bool) -> Case {
    let code = if daily {
        "horoscope_basic_daily_natal_3_slots"
    } else {
        "horoscope_premium_next_7_days_natal"
    };
    let catalog = fixture("json_db/llm_integration_services.json");
    let envelope = catalog["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["service_code"] == code)
        .unwrap()["example_request_json"]
        .clone();
    let public = &envelope["payload"];
    let input = if daily {
        let public = validate_public_request_for_service(code, public).unwrap();
        build_calculation_request_for_service(code, &public).unwrap()
    } else {
        let public = validate_period_public_request_for_service(code, public).unwrap();
        build_period_calculation_request_for_service(code, &public).unwrap()
    };
    let calculation = synthetic_calculation(&input, daily);
    let projection = validate_horoscope_calculation(code, public, &calculation, !daily).unwrap();
    let mut valid = if daily {
        fixture("tests/golden/horoscope_response_basic_daily_fake.json")
    } else {
        fixture("tests/golden/horoscope_period_response_premium_next_7_days_fake.json")
    };
    if daily {
        for (old, slot) in [
            "slot:morning:moon:natal_house:6",
            "slot:afternoon:mars:square:natal_moon",
            "slot:evening:venus:trine:natal_mercury",
        ]
        .iter()
        .zip(projection["slots"].as_array().unwrap())
        {
            let key = slot["transits_to_natal"][0]["evidence_key"]
                .as_str()
                .unwrap();
            valid = serde_json::from_str(&valid.to_string().replace(old, key)).unwrap();
        }
    } else {
        let public = validate_period_public_request_for_service(code, public).unwrap();
        let writer = build_period_writer_request(&public, &projection).unwrap();
        valid = fake_period_writer_response(&writer).unwrap();
        period_prose::enrich(&mut valid);
        valid["quality"]["provider"] = json!("mistral");
        let processed = postprocess_period_provider_response(&writer, valid.clone());
        assert!(
            validate_period_response_quality_gates(&writer, &processed).is_ok(),
            "period fixture quality: {:?}",
            validate_period_response_quality_gates(&writer, &processed)
        );
    }
    aggregate::mark_response(&mut valid, daily);
    let responses = if repair {
        if daily {
            vec!["Réponse sans JSON".into(), valid.to_string()]
        } else {
            let invalid = fake_period_writer_response(&{
                let public = validate_period_public_request_for_service(code, public).unwrap();
                build_period_writer_request(&public, &projection).unwrap()
            })
            .unwrap();
            vec![invalid.to_string(), valid.to_string()]
        }
    } else {
        vec![valid.to_string()]
    };
    Case {
        code,
        envelope,
        calculation,
        responses,
    }
}

fn case_service(code: &str, daily: bool) -> astral_llm_domain::integration::IntegrationService {
    let mut service = service(
        code,
        if daily {
            "horoscope_basic_daily_natal"
        } else {
            "horoscope_period_natal"
        },
        CalculationMode::None,
        if daily {
            "horoscope_basic_daily_natal_request_v3"
        } else {
            "horoscope_period_natal_request_v3"
        },
    );
    service.profile_code = if daily {
        "natal_basic"
    } else {
        "natal_premium"
    }
    .into();
    service
}

async fn run_case(daily: bool, repair: bool) {
    let Case {
        code,
        envelope,
        calculation,
        responses,
    } = prepare_case(daily, repair);
    let local = LocalMistral::new(responses);
    let persistence = Arc::new(persistence::CapturePersistence::default());
    let use_case = use_case(&local, true, persistence.clone());
    let calc = HoroscopeCalculator {
        calls: Mutex::new(Vec::new()),
    };
    let service = case_service(code, daily);
    let job = ValidatedIntegrationJob {
        service_code: code.into(),
        profile_code: code.into(),
        payload: envelope["payload"].clone(),
        envelope,
        user_language: "fr".into(),
        audience_level: "beginner".into(),
    };
    let result = IntegrationJobExecutor::new(&calc, &use_case)
        .execute(&service, &job, Some("00000000-0000-0000-0000-000000000456"))
        .await
        .unwrap();
    let UnifiedReadingOutcome::Json(result) = result.outcome else {
        panic!("expected horoscope JSON")
    };
    {
        let calls = calc.calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, if daily { "daily" } else { "period" });
        assert!(calls[0].1.is_object());
    }
    assert_eq!(result["calculation"], calculation);
    assert_eq!(result["reading_status"], "available");
    aggregate::check_response(&result["reading"], daily);
    assert_eq!(result["reading"]["quality"]["provider"], "mistral");
    let writer = &result[if daily {
        "interpretation_request"
    } else {
        "writer_request"
    }];
    assert!(writer.is_object());
    let steps: &[&str] = match (daily, repair) {
        (true, false) => &["horoscope_daily_writer"],
        (true, true) => &["horoscope_daily_writer", "horoscope_daily_json_repair"],
        (false, false) => &["horoscope_period_writer"],
        (false, true) => &["horoscope_period_writer", "horoscope_period_quality_retry"],
    };
    check_transport(&local, steps, writer, daily);
    check_persistence(&persistence, steps);
    if daily && !repair {
        check_mistral_schema_levels(&local).await;
    }
    if repair && daily {
        assert_eq!(result["reading"]["quality"]["repair_attempted"], true);
    }
}

#[tokio::test]
async fn daily_writer_and_json_repair_use_local_mistral() {
    run_case(true, false).await;
    run_case(true, true).await;
}

#[tokio::test]
async fn period_writer_and_quality_retry_use_local_mistral() {
    run_case(false, false).await;
    run_case(false, true).await;
}

#[tokio::test]
async fn default_mistral_catalog_rejects_reasoning_before_transport() {
    for daily in [true, false] {
        let case = prepare_case(daily, false);
        let local = LocalMistral::new(Vec::new());
        let use_case = use_case(&local, false, Arc::default());
        let calc = HoroscopeCalculator {
            calls: Mutex::new(Vec::new()),
        };
        let job = ValidatedIntegrationJob {
            service_code: case.code.into(),
            profile_code: case.code.into(),
            payload: case.envelope["payload"].clone(),
            envelope: case.envelope,
            user_language: "fr".into(),
            audience_level: "beginner".into(),
        };
        let error = IntegrationJobExecutor::new(&calc, &use_case)
            .execute(
                &case_service(case.code, daily),
                &job,
                Some("horoscope-reference"),
            )
            .await
            .unwrap_err();
        assert!(error
            .detail()
            .message
            .contains("model does not support requested reasoning_effort"));
        assert_eq!(calc.calls.lock().unwrap().len(), 1);
        assert!(local.provider.requests.lock().unwrap().is_empty());
        assert!(local.bodies.lock().unwrap().is_empty());
    }
}
