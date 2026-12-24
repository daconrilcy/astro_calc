use astral_contracts::horoscope_service_descriptor;
use astral_llm_domain::integration::IntegrationService;
use serde_json::json;

pub(super) fn service_catalog_item(service: &IntegrationService) -> serde_json::Value {
    json!({
        "service_code": service.service_code,
        "label_fr": service.label_fr,
        "description_fr": service.description_fr,
        "availability": service.availability.as_str(),
        "interpretation_profile_code": service.profile_code,
        "generation_mode": profile_generation_mode(service),
        "orchestration_mode": service.orchestration_mode,
        "calculation_mode": service.calculation_mode.as_str(),
        "quality_tier": quality_tier(service),
        "async_recommended": service.supports_async,
        "supports_async": service.supports_async,
        "supports_mercure": service.supports_mercure,
        "api_surface": service_api_surface(service),
        "contracts": service_contracts(service),
        "endpoints": {
            "submit_async": service.async_endpoint,
            "contract_detail": format!("/v1/services/{}/contract", service.service_code),
        }
    })
}

pub(super) fn service_contracts(service: &IntegrationService) -> serde_json::Value {
    json!({
        "service_request": service.service_request_contract,
        "payload": service.payload_contract,
        "service_response": service.service_response_contract,
        "calculation_output": service.calculation_output_contract,
        "reading_output": service.reading_output_contract,
    })
}

pub(super) fn service_api_surface(service: &IntegrationService) -> serde_json::Value {
    let protected = service.service_request_contract == "integration_job_request_v2";
    json!({
        "async_job_v1_status": if protected { "migration_required" } else { "current" },
        "async_job_v2_status": if protected { "current" } else { "not_available" },
        "sync_legacy_status": if service.supports_sync_legacy { "legacy" } else { "not_available" },
        "public_gateway_v2_status": if recommended_gateway_v2_path(service).is_some() {
            "current"
        } else {
            "not_available"
        },
        "recommended_entrypoint": recommended_gateway_v2_path(service),
    })
}

pub(super) fn service_schema_links(service: &IntegrationService) -> serde_json::Value {
    let request = format!("/v1/schemas/{}", service.service_request_contract);
    let status = format!("/v1/schemas/{}", service.service_response_contract);
    let mut links = json!({
        "payload": format!("/v1/schemas/{}", service.payload_contract),
        "reading_output": format!("/v1/schemas/{}", service.reading_output_contract),
    });
    let (request_key, status_key) =
        if service.service_request_contract == "integration_job_request_v2" {
            ("integration_job_request_v2", "integration_job_status_v2")
        } else {
            ("integration_job_request_v1", "integration_job_status_v1")
        };
    links[request_key] = json!(request);
    links[status_key] = json!(status);
    if let Some(contract) = &service.calculation_output_contract {
        links["calculation_output"] = json!(format!("/v1/schemas/{contract}"));
    }
    links
}

pub(super) fn service_mapping_notes(service: &IntegrationService) -> Vec<&'static str> {
    if let Some(descriptor) = horoscope_service_descriptor(&service.service_code) {
        return horoscope_mapping_notes(
            astral_contracts::horoscope_request_contract_version(&descriptor.service_code)
                .unwrap_or(""),
        );
    }

    match service.calculation_mode {
        astral_llm_domain::CalculationMode::SimplifiedNatal => vec![
            "payload = astro_simplified_natal_request_v2",
            "orchestration: calcul simplifié puis lecture natal_simplified",
        ],
        astral_llm_domain::CalculationMode::FullNatal => vec![
            "payload = astro_engine_request_v2",
            "orchestration: calcul moteur puis mapping engine → generate_reading_request",
        ],
        astral_llm_domain::CalculationMode::None => vec![
            "payload = generate_reading_request_v1",
            "interpretation_profile_code must match service profile_code",
        ],
    }
}

pub(super) fn service_validation_notes(service: &IntegrationService) -> Vec<String> {
    let mut notes = vec![
        format!(
            "Envelope validated against {}",
            service.service_request_contract
        ),
        format!("Payload validated against {}", service.payload_contract),
    ];
    if service.is_from_payload() {
        notes.push(format!(
            "payload.product_context.interpretation_profile_code must equal '{}'",
            service.profile_code
        ));
    } else if let Some(descriptor) = horoscope_service_descriptor(&service.service_code) {
        notes.push("chart_calculation_id is required".into());
        if horoscope_daily_requires_location(descriptor) {
            notes.push(
                "location.latitude and location.longitude are required for local chart calculation"
                    .into(),
            );
        }
    }
    notes
}

fn horoscope_mapping_notes(public_request_contract: &str) -> Vec<&'static str> {
    match public_request_contract {
        "horoscope_daily_natal_request_v3" | "horoscope_basic_daily_natal_request_v3" | "horoscope_premium_daily_local_request_v3" => vec![
            "payload = horoscope daily public request",
            "orchestration: calculator horoscope facts -> deterministic scoring -> structured horoscope response",
        ],
        "horoscope_period_natal_request_v3" => vec![
            "payload = horoscope period public request",
            "orchestration: time window resolver -> scan plan -> calculator period facts -> structured period response",
        ],
        _ => vec!["horoscope service contract is not documented"],
    }
}

fn horoscope_daily_requires_location(descriptor: &astral_contracts::ServiceDescriptor) -> bool {
    descriptor.service_code == astral_contracts::HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE
}

fn recommended_gateway_v2_path(service: &IntegrationService) -> Option<&'static str> {
    match service.service_code.as_str() {
        "natal_simplified" => Some("/v2/natal/simplified/free"),
        "natal_basic" => Some("/v2/natal/full/basic"),
        "natal_premium" => Some("/v2/natal/full/premium"),
        "natal_light" => Some("/v2/natal/full/free"),
        "horoscope_free_daily" => Some("/v2/horoscope/daily/free"),
        "horoscope_basic_daily_natal_3_slots" => Some("/v2/horoscope/daily/basic"),
        "horoscope_premium_daily_local_2h_slots" => Some("/v2/horoscope/daily/premium"),
        "horoscope_free_next_7_days_natal" => Some("/v2/horoscope/period/free"),
        "horoscope_basic_next_7_days_natal" => Some("/v2/horoscope/period/basic"),
        "horoscope_premium_next_7_days_natal" => Some("/v2/horoscope/period/premium"),
        _ => None,
    }
}

fn profile_generation_mode(service: &IntegrationService) -> Option<&str> {
    match service.profile_code.as_str() {
        "natal_simplified" => Some("single_pass"),
        "natal_light" | "natal_basic" => Some("single_pass"),
        "natal_premium" | "natal_premium_plus" => Some("chapter_orchestrated"),
        _ => None,
    }
}

fn quality_tier(service: &IntegrationService) -> Option<&'static str> {
    match service.service_code.as_str() {
        "natal_simplified" => Some("simplified"),
        "natal_light" => Some("light"),
        "natal_basic" => Some("basic"),
        "natal_premium" => Some("premium"),
        "natal_premium_plus" => Some("premium_plus"),
        "horoscope_free_daily" | "horoscope_free_next_7_days_natal" => Some("free"),
        "horoscope_basic_daily_natal_3_slots" | "horoscope_basic_next_7_days_natal" => {
            Some("basic")
        }
        "horoscope_premium_daily_local_2h_slots" | "horoscope_premium_next_7_days_natal" => {
            Some("premium")
        }
        _ => None,
    }
}
