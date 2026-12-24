use std::collections::HashSet;

#[test]
fn horoscope_service_codes_are_unique_in_shared_registry() {
    let mut seen = HashSet::new();
    for descriptor in astral_contracts::HOROSCOPE_SERVICE_DESCRIPTORS {
        assert!(
            seen.insert(descriptor.service_code),
            "duplicate service code: {}",
            descriptor.service_code
        );
    }
}

#[test]
fn service_descriptor_contract_mapping_stays_directionally_correct() {
    let period = astral_contracts::horoscope_service_descriptor(
        astral_contracts::HOROSCOPE_PREMIUM_NEXT_7_DAYS_NATAL_SERVICE_CODE,
    )
    .expect("descriptor");

    assert_eq!(
        period.contracts.calculator_request_contract,
        "horoscope_period_calculation_request_v2"
    );
    assert_eq!(
        period.contracts.public_response_contract,
        "horoscope_period_response"
    );
}

#[test]
fn gateway_versions_match_job_descriptors_for_all_services() {
    let expected = [
        ("horoscope_free_daily", "horoscope_daily_natal_request_v3"),
        (
            "horoscope_basic_daily_natal_3_slots",
            "horoscope_basic_daily_natal_request_v3",
        ),
        (
            "horoscope_premium_daily_local_2h_slots",
            "horoscope_premium_daily_local_request_v3",
        ),
        (
            "horoscope_free_next_7_days_natal",
            "horoscope_period_natal_request_v3",
        ),
        (
            "horoscope_basic_next_7_days_natal",
            "horoscope_period_natal_request_v3",
        ),
        (
            "horoscope_premium_next_7_days_natal",
            "horoscope_period_natal_request_v3",
        ),
    ];
    for (service, version) in expected {
        assert_eq!(
            astral_contracts::horoscope_request_contract_version(service),
            Some(version)
        );
        assert!(astral_contracts::horoscope_service_descriptor(service).is_some());
        assert_eq!(
            astral_contracts::horoscope_service_descriptor(service)
                .unwrap()
                .contracts
                .public_request_contract,
            version
        );
    }
    assert_eq!(
        astral_contracts::horoscope_request_contract_version("unknown"),
        None
    );
}
