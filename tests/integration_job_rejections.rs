use super::*;

#[tokio::test]
async fn horoscope_calculator_rejections_are_terminal_without_generation() {
    let catalog: serde_json::Value =
        serde_json::from_str(include_str!("../json_db/llm_integration_services.json")).unwrap();
    for (code, mode, contract) in [
        (
            "horoscope_free_daily",
            "horoscope_daily_natal",
            "horoscope_daily_natal_request_v3",
        ),
        (
            "horoscope_free_next_7_days_natal",
            "horoscope_period_natal",
            "horoscope_period_natal_request_v3",
        ),
    ] {
        let payload = catalog["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["service_code"] == code)
            .unwrap()["example_request_json"]["payload"]
            .clone();
        let provider = Arc::new(CaptureProvider::new(ProviderKind::OpenAi));
        let use_case = use_case_with_capture(provider.clone());
        let calculator = FixtureCalculator::unused();
        let executor = IntegrationJobExecutor::new(&calculator, &use_case);
        let service = service(code, mode, CalculationMode::None, contract);
        let job = astral_llm_application::ValidatedIntegrationJob {
            service_code: code.into(),
            profile_code: service.profile_code.clone(),
            envelope: serde_json::Value::Null,
            payload,
            user_language: "fr".into(),
            audience_level: "beginner".into(),
        };
        let error = executor
            .execute(&service, &job, Some("reserved-id"))
            .await
            .err()
            .unwrap();
        assert_eq!(error.detail().code.as_str(), "INVALID_INPUT");
        assert!(provider.requests.lock().await.is_empty());
    }
}
