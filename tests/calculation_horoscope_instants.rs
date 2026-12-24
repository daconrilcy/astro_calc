use std::collections::HashMap;
use std::sync::Arc;

use astral_calculator::astrology::ephemeris::SwissEphemerisEngine;
use astral_calculator::domain::{
    CandidateBirth, CandidateRequest, CandidateSelection, RuntimeOptions,
};
use astral_calculator::features::horoscope::application::horoscope_service::{
    HoroscopeCandidateContext, HoroscopeInstantPlan,
};
use astral_calculator::features::horoscope::application::HoroscopeService;
use astral_calculator::features::horoscope::{
    build_horoscope_daily_calculation_request_from_public,
    build_horoscope_period_calculation_request_from_public, HoroscopeCalculationRequest,
    HoroscopeCalculationSlotRequest, HoroscopePeriod, HoroscopePeriodCalculationRequest,
    HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE, HOROSCOPE_PREMIUM_NEXT_7_DAYS_NATAL_SERVICE_CODE,
};
use astral_calculator::features::natal::application::natal_calculation_service::{
    CandidateProjectionOptions, NatalCalculationService,
};
use astral_calculator::infra::db::{
    calculation_repository::CalculationRepository, catalog_repository::CatalogRepository,
    horoscope_repository::HoroscopeRepository, reference_repository::ReferenceRepository,
};
use serde_json::json;
use sqlx::{postgres::PgPoolOptions, PgPool};

type Service = HoroscopeService<
    CalculationRepository,
    HoroscopeRepository,
    ReferenceRepository,
    SwissEphemerisEngine,
>;

pub(super) struct Setup {
    service: Service,
    selection: CandidateSelection,
    options: RuntimeOptions,
    pub(super) context: HoroscopeCandidateContext<SwissEphemerisEngine>,
    pub(super) catalog: HoroscopeRepository,
}

impl Setup {
    pub(super) async fn context_with_house(
        &self,
        house: &str,
    ) -> HoroscopeCandidateContext<SwissEphemerisEngine> {
        self.service
            .load_candidate_context_with_house(
                self.context.chart_id(),
                &self.selection,
                &self.options,
                "p7-plan",
                Some(house),
            )
            .await
            .unwrap()
    }

    pub(super) async fn new() -> Self {
        Self::new_for_profile("traditional").await
    }

    pub(super) async fn new_for_profile(school: &str) -> Self {
        let pool = isolated_pool().await;
        let version: i32 = sqlx::query_scalar(
            "SELECT id FROM astral_reference_versions WHERE version = 'calculation_2026_v1'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let selection: CandidateSelection = serde_json::from_value(json!({
            "astrology_profile": school, "reference_version_id": version,
            "interpretation_profile_code": "natal_basic", "predictive_profile_code": "daily"
        }))
        .unwrap();
        let label = format!(
            "p7-B-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let request: CandidateRequest<CandidateBirth> = serde_json::from_value(json!({
            "subject_label": label, "selection": selection,
            "input": {"date":"2000-01-01","precision":{"precision":"exact","time":"12:00:00","timezone":"UTC"},
                "systems":{"zodiacal_reference_system":"tropical","coordinate_reference_system":"geocentric","house_system":"placidus"},
                "location":{"latitude_deg":48.8566,"longitude_deg":2.3522}}
        })).unwrap();
        let path = std::env::var_os("ASTRAL_EPHEMERIS_PATH").expect("isolated ephemeris required");
        let engine = Arc::new(SwissEphemerisEngine::new(&path));
        let options = RuntimeOptions::default();
        let natal = NatalCalculationService::new(
            CalculationRepository::new(pool.clone()),
            CatalogRepository::new(pool.clone()),
            ReferenceRepository::new(pool.clone()),
            engine.clone(),
            options.clone(),
        );
        let result = natal
            .calculate_candidate(
                request,
                CandidateProjectionOptions {
                    client_scope: "p7-plan".into(),
                    product_code: "basic".into(),
                    language_code: "fr".into(),
                    client_idempotency_key: None,
                },
            )
            .await
            .unwrap();
        let service = HoroscopeService::new(
            CalculationRepository::new(pool.clone()),
            HoroscopeRepository::new(pool.clone()),
            ReferenceRepository::new(pool.clone()),
            engine,
        );
        let catalog = HoroscopeRepository::new(pool);
        let context = service
            .load_candidate_context(result.chart_calculation_id, &selection, &options, "p7-plan")
            .await
            .unwrap();
        Self {
            service,
            selection,
            options,
            context,
            catalog,
        }
    }

    pub(super) async fn daily(&self) -> HoroscopeCalculationRequest {
        build_horoscope_daily_calculation_request_from_public(
            &self.catalog, HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE,
            &json!({"date":"2026-06-07","timezone":"UTC","chart_calculation_id":self.context.chart_id().to_string()}),
        ).await.unwrap()
    }

    pub(super) async fn period(&self) -> HoroscopePeriodCalculationRequest {
        build_horoscope_period_calculation_request_from_public(
            &self.catalog, HOROSCOPE_PREMIUM_NEXT_7_DAYS_NATAL_SERVICE_CODE,
            &json!({"anchor_date":"2026-06-07","timezone":"Europe/Paris","chart_calculation_id":self.context.chart_id().to_string()}),
        ).await.unwrap()
    }
}

async fn isolated_pool() -> PgPool {
    let expected =
        std::env::var("ASTRAL_CALCULATION_TEST_DATABASE").expect("isolated database required");
    assert!(expected.starts_with('p') && expected.contains('_'));
    let pool = PgPoolOptions::new()
        .max_connections(8)
        .connect(&std::env::var("DATABASE_URL").expect("DATABASE_URL required"))
        .await
        .unwrap();
    let identity: (String, String) = sqlx::query_as("SELECT current_database(), current_schema()")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(identity, (expected, "public".into()));
    pool
}

#[test]
fn civil_slots_reject_gaps_collisions_and_unresolved_repetitions() {
    let slot =
        |key: &str, start: &str, end: &str, reference: &str| HoroscopeCalculationSlotRequest {
            slot_code: key.into(),
            start_local_time: start.into(),
            end_local_time: end.into(),
            reference_local_time: reference.into(),
        };
    let mut request = HoroscopeCalculationRequest {
        contract_version: "test".into(),
        service_code: "test".into(),
        period: HoroscopePeriod {
            date: "2026-03-29".into(),
            timezone: "Europe/Paris".into(),
        },
        chart_calculation_id: "1".into(),
        location: None,
        slot_profile_code: None,
        house_system_code: None,
        calculation_features: vec![],
        slots: vec![slot("gap", "02:00", "03:00", "02:30")],
    };
    assert!(HoroscopeInstantPlan::daily(&request, &HashMap::new()).is_err());
    request.period.date = "2026-10-25".into();
    assert!(HoroscopeInstantPlan::daily(&request, &HashMap::new()).is_err());
    let offsets = HashMap::from([("gap".into(), 7200)]);
    let plan = HoroscopeInstantPlan::daily(&request, &offsets).unwrap();
    assert_eq!(
        plan.instants()[0].utc().to_rfc3339(),
        "2026-10-25T00:30:00+00:00"
    );
    let wrong = HashMap::from([("gap".into(), 3600)]);
    let later = HoroscopeInstantPlan::daily(&request, &wrong).unwrap();
    assert_ne!(plan.instants()[0].utc(), later.instants()[0].utc());
    request.period.date = "2026-11-01".into();
    request.period.timezone = "America/Havana".into();
    request.slots = vec![
        slot("midnight", "00:00", "06:00", "00:00"),
        slot("morning", "06:00", "12:00", "06:00"),
        slot("noon", "12:00", "18:00", "12:00"),
        slot("evening", "18:00", "00:00", "18:00"),
    ];
    assert!(HoroscopeInstantPlan::daily(&request, &HashMap::new()).is_err());
    for (offset, hour) in [(-14400, "04"), (-18000, "05")] {
        let offsets = HashMap::from([("midnight".into(), offset)]);
        let plan = HoroscopeInstantPlan::daily(&request, &offsets).unwrap();
        assert_eq!(plan.instants().len(), 4);
        assert_eq!(
            plan.instants()[0].utc().to_rfc3339(),
            format!("2026-11-01T{hour}:00:00+00:00")
        );
    }
    assert!(
        HoroscopeInstantPlan::daily(&request, &HashMap::from([("midnight".into(), -10800)]))
            .is_err()
    );
    request.period.date = "2026-06-07".into();
    request.period.timezone = "UTC".into();
    request.slots = vec![
        slot("same", "04:00", "08:00", "06:00"),
        slot("same", "12:00", "16:00", "14:00"),
    ];
    assert!(HoroscopeInstantPlan::daily(&request, &HashMap::new()).is_err());
    request.slots[1] = slot("other", "04:00", "08:00", "06:00");
    assert!(HoroscopeInstantPlan::daily(&request, &HashMap::new()).is_err());
}

#[tokio::test]
async fn candidate_plans_validate_catalogue_and_normalize_order() {
    let setup = Setup::new().await;
    let mut daily = setup.daily().await;
    let initial = setup.context.daily_plan(&daily, &HashMap::new()).unwrap();
    assert_eq!(initial.instants().len(), 3);
    daily.slots.reverse();
    let reversed = setup.context.daily_plan(&daily, &HashMap::new()).unwrap();
    assert_eq!(initial.instants(), reversed.instants());
    daily.chart_calculation_id = "-1".into();
    assert!(setup.context.daily_plan(&daily, &HashMap::new()).is_err());
    daily.chart_calculation_id = setup.context.chart_id().to_string();
    daily.slots[0].slot_code = daily.slots[1].slot_code.clone();
    assert!(setup.context.daily_plan(&daily, &HashMap::new()).is_err());

    let mut period = setup.period().await;
    let initial = setup.context.period_plan(&period).unwrap();
    assert_eq!(initial.instants().len(), 28);
    period.scan_plan.snapshots.reverse();
    assert_eq!(
        initial.instants(),
        setup.context.period_plan(&period).unwrap().instants()
    );
    period.period_resolution["included_dates"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_eq!(
        initial.instants(),
        setup.context.period_plan(&period).unwrap().instants()
    );
    period
        .scan_plan
        .snapshots
        .retain(|s| s.date != "2026-06-10");
    period.scan_plan.snapshot_count = period.scan_plan.snapshots.len() as i32;
    assert!(setup.context.period_plan(&period).is_err());
    let mut invalid = setup.period().await;
    invalid.scan_plan.snapshots[0].snapshot_key =
        invalid.scan_plan.snapshots[1].snapshot_key.clone();
    assert!(setup.context.period_plan(&invalid).is_err());
    let mut invalid = setup.period().await;
    invalid.scan_plan.snapshots[0].reference_datetime_utc = "2026-06-07T01:00:00+00:00".into();
    assert!(setup.context.period_plan(&invalid).is_err());
}

#[tokio::test]
async fn stale_chart_provenance_and_school_are_rejected() {
    let setup = Setup::new().await;
    let mut stale = setup.options.clone();
    stale.engine_version.push_str("-stale");
    assert!(setup
        .service
        .load_candidate_context(
            setup.context.chart_id(),
            &setup.selection,
            &stale,
            "p7-plan"
        )
        .await
        .is_err());
    assert!(setup
        .service
        .load_candidate_context(
            setup.context.chart_id(),
            &setup.selection,
            &setup.options,
            "other-client"
        )
        .await
        .is_err());
    let mut other_school = setup.selection.clone();
    other_school.astrology_profile = astral_calculator::domain::AstrologyProfile::Modern;
    assert!(setup
        .service
        .load_candidate_context(
            setup.context.chart_id(),
            &other_school,
            &setup.options,
            "p7-plan"
        )
        .await
        .is_err());
}

#[tokio::test]
async fn civil_week_is_validated_against_the_catalogue() {
    use astral_calculator::features::horoscope::HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE;
    let setup = Setup::new().await;
    let mut request = build_horoscope_period_calculation_request_from_public(
        &setup.catalog,
        HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE,
        &json!({"anchor_date":"2018-11-04","timezone":"America/Sao_Paulo","chart_calculation_id":setup.context.chart_id().to_string()}),
    ).await.unwrap();
    assert_eq!(
        setup
            .context
            .period_plan(&request)
            .unwrap()
            .instants()
            .len(),
        7
    );
    request.scan_plan.snapshots[0].reference_time_local = "04:00".into();
    request.scan_plan.snapshots[0].reference_datetime_local = "2018-11-04T04:00:00".into();
    request.scan_plan.snapshots[0].reference_datetime_utc = "2018-11-04T06:00:00+00:00".into();
    assert!(setup.context.period_plan(&request).is_err());
}

#[tokio::test]
async fn disjoint_civil_week_matches_the_catalogue_after_permutation() {
    use astral_calculator::features::horoscope::HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE;
    let setup = Setup::new().await;
    let mut request = build_horoscope_period_calculation_request_from_public(
        &setup.catalog,
        HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE,
        &json!({"anchor_date":"1867-10-12","timezone":"America/Juneau","chart_calculation_id":setup.context.chart_id().to_string()}),
    ).await.unwrap();
    request.period_resolution["included_dates"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_eq!(
        setup
            .context
            .period_plan(&request)
            .unwrap()
            .instants()
            .len(),
        7
    );
    request.period_resolution["end_datetime_utc"] = json!("1867-10-18T08:57:41+00:00");
    assert!(setup.context.period_plan(&request).is_err());
}
