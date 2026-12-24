use astral_calculator::application::ports::{
    HoroscopeBuilderCatalog, HoroscopePeriodProfile, HoroscopeScanProfileDefinition,
    HoroscopeServiceProfile, HoroscopeTimeSlotProfile,
};
use astral_calculator::features::horoscope::{
    build_horoscope_daily_calculation_request_from_public,
    build_horoscope_period_calculation_request_from_public,
    HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE, HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE,
    HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE,
};
use astral_calculator::shared::error::RuntimeError;
use async_trait::async_trait;
use serde_json::json;

#[derive(Clone)]
struct FakeHoroscopeBuilderCatalog {
    services: Vec<HoroscopeServiceProfile>,
    slots: Vec<HoroscopeTimeSlotProfile>,
    period_profiles: Vec<HoroscopePeriodProfile>,
    scan_profiles: Vec<HoroscopeScanProfileDefinition>,
}

impl FakeHoroscopeBuilderCatalog {
    fn seeded() -> Self {
        Self {
            services: vec![
                HoroscopeServiceProfile {
                    service_code: HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE.to_string(),
                    time_slot_profile_code: Some("daily_3_slots".into()),
                    house_system_code: None,
                    period_profile_code: None,
                    scan_profile_code: None,
                },
                HoroscopeServiceProfile {
                    service_code: HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE.to_string(),
                    time_slot_profile_code: Some("daily_2h_slots".into()),
                    house_system_code: Some("placidus".to_string()),
                    period_profile_code: None,
                    scan_profile_code: None,
                },
                HoroscopeServiceProfile {
                    service_code: HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE.to_string(),
                    time_slot_profile_code: None,
                    house_system_code: None,
                    period_profile_code: Some("next_7_days".to_string()),
                    scan_profile_code: Some("daily_noon_7_days".to_string()),
                },
            ],
            slots: vec![
                HoroscopeTimeSlotProfile {
                    service_code: HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE.to_string(),
                    slot_code: "all_day".to_string(),
                    start_local_time: "00:00".to_string(),
                    end_local_time: "23:59".to_string(),
                    reference_local_time: "12:00".to_string(),
                    sort_order: 1,
                },
                HoroscopeTimeSlotProfile {
                    service_code: HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE.to_string(),
                    slot_code: "morning".to_string(),
                    start_local_time: "08:00".to_string(),
                    end_local_time: "10:00".to_string(),
                    reference_local_time: "09:00".to_string(),
                    sort_order: 2,
                },
                HoroscopeTimeSlotProfile {
                    service_code: HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE.to_string(),
                    slot_code: "early".to_string(),
                    start_local_time: "06:00".to_string(),
                    end_local_time: "08:00".to_string(),
                    reference_local_time: "07:00".to_string(),
                    sort_order: 1,
                },
            ],
            period_profiles: vec![HoroscopePeriodProfile {
                period_profile_code: "next_7_days".to_string(),
                resolution_strategy: "anchor_forward_days".to_string(),
                duration_days: Some(7),
                week_offset: None,
                included_days: Some(Vec::new()),
                is_enabled: true,
                sort_order: 1,
            }],
            scan_profiles: vec![HoroscopeScanProfileDefinition {
                scan_profile_code: "daily_noon_7_days".to_string(),
                granularity: "daily".to_string(),
                reference_time_local: "12:00".to_string(),
                expected_snapshots_per_day: 1,
                is_enabled: true,
            }],
        }
    }
}

#[async_trait]
impl HoroscopeBuilderCatalog for FakeHoroscopeBuilderCatalog {
    async fn horoscope_service_profiles(
        &self,
    ) -> Result<Vec<HoroscopeServiceProfile>, RuntimeError> {
        Ok(self.services.clone())
    }

    async fn horoscope_time_slot_profiles(
        &self,
    ) -> Result<Vec<HoroscopeTimeSlotProfile>, RuntimeError> {
        Ok(self.slots.clone())
    }

    async fn astral_time_period_profiles(
        &self,
    ) -> Result<Vec<HoroscopePeriodProfile>, RuntimeError> {
        Ok(self.period_profiles.clone())
    }

    async fn horoscope_scan_profiles(
        &self,
    ) -> Result<Vec<HoroscopeScanProfileDefinition>, RuntimeError> {
        Ok(self.scan_profiles.clone())
    }
}

#[tokio::test]
async fn free_daily_builder_keeps_public_surface_minimal() {
    let repository = FakeHoroscopeBuilderCatalog::seeded();
    let request = build_horoscope_daily_calculation_request_from_public(
        &repository,
        HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE,
        &json!({
            "date": "2026-06-14",
            "timezone": "Europe/Paris",
            "chart_calculation_id": "chart-1",
            "location": {
                "latitude": 48.8566,
                "longitude": 2.3522,
                "label": "Paris"
            }
        }),
    )
    .await
    .expect("daily request");

    assert_eq!(request.contract_version, "horoscope_calculation_request");
    assert_eq!(
        request.service_code,
        HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE
    );
    assert!(request.location.is_none());
    assert!(request.house_system_code.is_none());
    assert!(request.slot_profile_code.is_none());
    assert!(request.calculation_features.is_empty());
    assert_eq!(request.slots.len(), 1);
}

#[tokio::test]
async fn premium_daily_builder_requires_location_and_enables_local_features() {
    let repository = FakeHoroscopeBuilderCatalog::seeded();
    let err = build_horoscope_daily_calculation_request_from_public(
        &repository,
        HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE,
        &json!({
            "date": "2026-06-14",
            "timezone": "Europe/Paris",
            "chart_calculation_id": "chart-1"
        }),
    )
    .await
    .expect_err("location required");
    assert_eq!(err, "HOROSCOPE_LOCATION_REQUIRED");

    let request = build_horoscope_daily_calculation_request_from_public(
        &repository,
        HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE,
        &json!({
            "date": "2026-06-14",
            "timezone": "Europe/Paris",
            "chart_calculation_id": "chart-1",
            "location": {
                "latitude": 48.8566,
                "longitude": 2.3522,
                "label": "Paris"
            }
        }),
    )
    .await
    .expect("premium daily request");

    assert_eq!(request.slot_profile_code.as_deref(), Some("daily_2h_slots"));
    assert!(request.location.is_some());
    assert_eq!(request.house_system_code.as_deref(), Some("placidus"));
    assert_eq!(request.slots[0].slot_code, "early");
    assert_eq!(request.slots[1].slot_code, "morning");
    assert!(request
        .calculation_features
        .iter()
        .any(|feature| feature == "local_chart"));
}

#[tokio::test]
async fn daily_builder_rejects_invalid_timezone_and_service_code() {
    let repository = FakeHoroscopeBuilderCatalog::seeded();
    let invalid_timezone = build_horoscope_daily_calculation_request_from_public(
        &repository,
        HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE,
        &json!({
            "date": "2026-06-14",
            "timezone": "Bad/Timezone",
            "chart_calculation_id": "chart-1"
        }),
    )
    .await
    .expect_err("timezone must fail");
    assert!(invalid_timezone.contains("timezone"));

    let invalid_service = build_horoscope_daily_calculation_request_from_public(
        &repository,
        "legacy_sync_daily",
        &json!({
            "date": "2026-06-14",
            "timezone": "Europe/Paris",
            "chart_calculation_id": "chart-1"
        }),
    )
    .await
    .expect_err("service must fail");
    assert_eq!(invalid_service, "HOROSCOPE_SERVICE_NOT_IMPLEMENTED");
}

#[tokio::test]
async fn period_builder_creates_canonical_scan_plan_for_v2_service() {
    let repository = FakeHoroscopeBuilderCatalog::seeded();
    let request = build_horoscope_period_calculation_request_from_public(
        &repository,
        HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE,
        &json!({
            "anchor_date": "2026-06-14",
            "timezone": "Europe/Paris",
            "chart_calculation_id": "chart-7"
        }),
    )
    .await
    .expect("period request");

    assert_eq!(
        request.contract_version,
        "horoscope_period_calculation_request"
    );
    assert_eq!(
        request.service_code,
        HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE
    );
    assert_eq!(request.scan_plan.scan_profile_code, "daily_noon_7_days");
    assert_eq!(request.scan_plan.snapshot_count, 7);
    assert_eq!(request.scan_plan.snapshots.len(), 7);
    assert_eq!(
        request.period_resolution["included_dates"]
            .as_array()
            .expect("included_dates")
            .len(),
        7
    );
}

#[tokio::test]
async fn period_builder_rejects_invalid_anchor_date() {
    let repository = FakeHoroscopeBuilderCatalog::seeded();
    let err = build_horoscope_period_calculation_request_from_public(
        &repository,
        HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE,
        &json!({
            "anchor_date": "2026/06/14",
            "timezone": "Europe/Paris",
            "chart_calculation_id": "chart-7"
        }),
    )
    .await
    .expect_err("anchor_date must fail");

    assert_eq!(err, "HOROSCOPE_PERIOD_ANCHOR_DATE_REQUIRED");
}

#[tokio::test]
async fn daily_slot_profile_comes_from_catalog_and_requires_a_value() {
    let mut repository = FakeHoroscopeBuilderCatalog::seeded();
    let premium = repository
        .services
        .iter_mut()
        .find(|p| p.service_code == HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE)
        .unwrap();
    premium.time_slot_profile_code = Some("alternate_slot_profile".into());
    let payload = json!({"date":"2026-06-14","timezone":"Europe/Paris",
        "chart_calculation_id":"chart-1","location":{"latitude":48.8566,"longitude":2.3522}});
    let request = build_horoscope_daily_calculation_request_from_public(
        &repository,
        HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE,
        &payload,
    )
    .await
    .unwrap();
    assert_eq!(
        request.slot_profile_code.as_deref(),
        Some("alternate_slot_profile")
    );
    repository
        .services
        .iter_mut()
        .find(|p| p.service_code == HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE)
        .unwrap()
        .time_slot_profile_code = None;
    assert_eq!(
        build_horoscope_daily_calculation_request_from_public(
            &repository,
            HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE,
            &payload
        )
        .await
        .unwrap_err(),
        "HOROSCOPE_SLOT_PROFILE_MISMATCH"
    );
}

#[tokio::test]
async fn basic_daily_requires_a_catalogue_profile_but_omits_it_from_the_request() {
    let mut repository = FakeHoroscopeBuilderCatalog::seeded();
    let payload =
        json!({"date":"2026-06-14","timezone":"Europe/Paris","chart_calculation_id":"chart-1"});
    let request = build_horoscope_daily_calculation_request_from_public(
        &repository,
        HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE,
        &payload,
    )
    .await
    .unwrap();
    assert_eq!(request.slot_profile_code, None);
    repository
        .services
        .iter_mut()
        .find(|p| p.service_code == HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE)
        .unwrap()
        .time_slot_profile_code = None;
    assert_eq!(
        build_horoscope_daily_calculation_request_from_public(
            &repository,
            HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE,
            &payload
        )
        .await
        .unwrap_err(),
        "HOROSCOPE_SLOT_PROFILE_MISMATCH"
    );
}

#[tokio::test]
async fn civil_week_boundaries_and_missing_scan_times() {
    use astral_calculator::features::horoscope::application::horoscope_service::HoroscopeInstantPlan;
    let repository = FakeHoroscopeBuilderCatalog::seeded();
    let payload = json!({"anchor_date":"2018-11-04","timezone":"America/Sao_Paulo","chart_calculation_id":"7"});
    let request = build_horoscope_period_calculation_request_from_public(
        &repository,
        HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE,
        &payload,
    )
    .await
    .unwrap();
    assert_eq!(
        request.period_resolution["start_datetime_utc"],
        "2018-11-04T03:00:00+00:00"
    );
    assert_eq!(
        request.period_resolution["start_datetime_local"],
        "2018-11-04T01:00:00"
    );
    assert_eq!(
        request.period_resolution["end_datetime_local"],
        "2018-11-11T00:00:00"
    );
    assert_eq!(
        HoroscopeInstantPlan::period(&request)
            .unwrap()
            .instants()
            .len(),
        7
    );

    let skipped =
        json!({"anchor_date":"2011-12-30","timezone":"Pacific/Apia","chart_calculation_id":"7"});
    assert!(build_horoscope_period_calculation_request_from_public(
        &repository,
        HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE,
        &skipped,
    )
    .await
    .is_err());
    let mut invalid_scan = repository.clone();
    invalid_scan.scan_profiles[0].reference_time_local = "00:30".into();
    assert!(build_horoscope_period_calculation_request_from_public(
        &invalid_scan,
        HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE,
        &payload,
    )
    .await
    .is_err());
}

#[tokio::test]
async fn repeated_midnight_requires_a_matching_explicit_offset() {
    use astral_calculator::features::horoscope::application::horoscope_service::HoroscopeInstantPlan;
    let repository = FakeHoroscopeBuilderCatalog::seeded();
    let mut request = build_horoscope_period_calculation_request_from_public(
        &repository,
        HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE,
        &json!({"anchor_date":"2026-11-01","timezone":"America/Havana","chart_calculation_id":"7"}),
    )
    .await
    .unwrap();
    assert_eq!(
        request.period_resolution["start_datetime_utc"],
        "2026-11-01T04:00:00+00:00"
    );
    request.scan_plan.snapshots[0].reference_time_local = "00:00".into();
    request.scan_plan.snapshots[0].reference_datetime_local = "2026-11-01T00:00:00".into();
    for hour in ["04", "05"] {
        request.scan_plan.snapshots[0].reference_datetime_utc =
            format!("2026-11-01T{hour}:00:00+00:00");
        assert!(HoroscopeInstantPlan::period(&request).is_err());
    }
    for (offset, hour) in [("-04:00", "04"), ("-05:00", "05")] {
        request.scan_plan.snapshots[0].reference_datetime_local =
            format!("2026-11-01T00:00:00{offset}");
        request.scan_plan.snapshots[0].reference_datetime_utc =
            format!("2026-11-01T{hour}:00:00+00:00");
        assert!(HoroscopeInstantPlan::period(&request).is_ok());
    }
    request.scan_plan.snapshots[0].reference_datetime_local = "2026-11-01T00:00:00-03:00".into();
    assert!(HoroscopeInstantPlan::period(&request).is_err());
}

#[tokio::test]
async fn disjoint_civil_week_uses_the_last_admissible_second() {
    use astral_calculator::features::horoscope::application::horoscope_service::HoroscopeInstantPlan;
    let repository = FakeHoroscopeBuilderCatalog::seeded();
    let mut request = build_horoscope_period_calculation_request_from_public(
        &repository,
        HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE,
        &json!({"anchor_date":"1867-10-12","timezone":"America/Juneau","chart_calculation_id":"7"}),
    )
    .await
    .unwrap();
    assert_eq!(
        request.period_resolution["start_datetime_utc"],
        "1867-10-11T08:57:41+00:00"
    );
    assert_eq!(
        request.period_resolution["end_datetime_utc"],
        "1867-10-19T08:57:41+00:00"
    );
    assert_eq!(
        request.scan_plan.snapshots[0].reference_datetime_utc,
        "1867-10-11T20:57:41+00:00"
    );
    assert_eq!(
        request.scan_plan.snapshots[6].reference_datetime_utc,
        "1867-10-17T20:57:41+00:00"
    );
    request.period_resolution["included_dates"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_eq!(
        HoroscopeInstantPlan::period(&request)
            .unwrap()
            .instants()
            .len(),
        7
    );
    request.period_resolution["end_datetime_utc"] = json!("1867-10-18T08:57:41+00:00");
    assert!(HoroscopeInstantPlan::period(&request).is_err());
}
