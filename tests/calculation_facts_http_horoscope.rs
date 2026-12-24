use astral_calculator::features::horoscope::{
    build_horoscope_daily_calculation_request_from_public,
    build_horoscope_period_calculation_request_from_public,
    HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE, HOROSCOPE_PREMIUM_NEXT_7_DAYS_NATAL_SERVICE_CODE,
};
use astral_calculator::infra::db::horoscope_repository::HoroscopeRepository;
use axum::http::StatusCode;
use serde_json::{json, Value};

use super::calculation_facts_http::{
    alias, assert_no_internal_data, assert_ok, post, HttpSetup, DAILY, NATAL, PERIOD,
};

async fn validate(setup: &HttpSetup, request: &Value) -> (StatusCode, Value) {
    let body = json!({"schema_version": request["contract_version"], "payload": request});
    setup
        .post("/v1/internal/calculations/validate", &body)
        .await
}

#[tokio::test]
async fn horoscope_validation_checks_link_scope_profile_and_native_coverage() {
    let setup = HttpSetup::new().await;
    let (daily, period) = requests(&setup, "traditional").await;
    let id = daily["request"]["chart_calculation_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let count = || async {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM astral_chart_calculations WHERE id::text = $1",
        )
        .bind(&id)
        .fetch_one(&setup.pool)
        .await
        .unwrap()
    };
    let before = count().await;
    let (outside_daily, outside_period) = requests_at(&setup, "traditional", "1750-01-01").await;
    for (path, request, outside) in [
        (DAILY, daily, outside_daily),
        (PERIOD, period, outside_period),
    ] {
        let (status, body) = validate(&setup, &request).await;
        assert_ok(status, &body);
        for field in ["id", "missing", "profile", "coverage"] {
            let mut bad = if field == "coverage" {
                outside.clone()
            } else {
                request.clone()
            };
            match field {
                "id" => bad["request"]["chart_calculation_id"] = json!("unreadable"),
                "missing" => bad["request"]["chart_calculation_id"] = json!(i32::MAX.to_string()),
                "profile" => bad["selection"]["astrology_profile"] = json!("modern"),
                _ => {}
            }
            let (status, body) = validate(&setup, &bad).await;
            assert!(!status.is_success(), "{field}: {status} {body}");
            let (calculation_status, calculation) = setup.post(path, &bad).await;
            assert_eq!(status, calculation_status, "{field}: {body} {calculation}");
            assert_eq!(
                body["error"]["code"], calculation["error"]["code"],
                "{field}"
            );
            if field == "id" {
                assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            }
            if field == "missing" || field == "profile" {
                assert_eq!(status, StatusCode::CONFLICT, "{field}: {body}");
                assert_eq!(
                    body["error"]["code"], "CHART_INCOMPATIBLE",
                    "{field}: {body}"
                );
            }
            assert!(body.get("facts").is_none());
            assert!(calculation.get("facts").is_none());
            if field == "coverage" {
                assert_eq!(body["error"]["code"], "EPHEMERIS_OUT_OF_RANGE", "{body}");
            }
        }
        let other = setup.router("another-client");
        let envelope = json!({"schema_version": request["contract_version"], "payload": request});
        let (status, body) = post(
            &other,
            "/v1/internal/calculations/validate",
            &envelope,
            Some("another-client"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT, "{body}");
        assert_eq!(body["error"]["code"], "CHART_INCOMPATIBLE", "{body}");
        assert!(body.get("facts").is_none());
        let (status, body) = post(&other, path, &request, Some("another-client"), None).await;
        assert_eq!(status, StatusCode::CONFLICT, "{body}");
        assert_eq!(body["error"]["code"], "CHART_INCOMPATIBLE", "{body}");
        assert!(body.get("facts").is_none());
    }
    assert_eq!(before, count().await);
}

async fn requests(setup: &HttpSetup, school: &str) -> (Value, Value) {
    requests_at(setup, school, "2026-06-07").await
}

async fn requests_at(setup: &HttpSetup, school: &str, date: &str) -> (Value, Value) {
    let natal = setup.natal(school, false);
    let (status, response) = setup.post(NATAL, &natal).await;
    assert_ok(status, &response);
    let id = response["calculation_result"]["chart_calculation_id"]
        .as_i64()
        .unwrap()
        .to_string();
    let catalog = HoroscopeRepository::new(setup.pool.clone());
    let daily = build_horoscope_daily_calculation_request_from_public(
        &catalog,
        HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE,
        &json!({"date":date,"timezone":"UTC","chart_calculation_id":id}),
    )
    .await
    .unwrap();
    let period = build_horoscope_period_calculation_request_from_public(
        &catalog,
        HOROSCOPE_PREMIUM_NEXT_7_DAYS_NATAL_SERVICE_CODE,
        &json!({"anchor_date":date,"timezone":"Europe/Paris","chart_calculation_id":id}),
    )
    .await
    .unwrap();
    let selection = natal["request"]["selection"].clone();
    (
        json!({"contract_version":"horoscope_calculation_request_v2","selection":selection,"request":daily}),
        json!({"contract_version":"horoscope_period_calculation_request_v2","selection":selection,"request":period}),
    )
}

#[tokio::test]
async fn horoscope_routes_return_real_linked_facts_and_match_aliases() {
    let setup = HttpSetup::new().await;
    for school in ["traditional", "modern"] {
        let (daily, period) = requests(&setup, school).await;
        for (path, request, version) in [
            (DAILY, daily, "horoscope_calculation_response_v2"),
            (PERIOD, period, "horoscope_period_calculation_response_v2"),
        ] {
            let request_version = request["contract_version"].as_str().unwrap();
            let paths = setup.registry.validation_paths(request_version, &request);
            assert!(paths.is_empty(), "{request_version}: {paths:?}");
            let (status, result) = setup.post(path, &request).await;
            assert_ok(status, &result);
            setup.registry.validate(version, &result).unwrap();
            assert_eq!(result["contract_version"], version);
            assert!(result["facts"]["days"]
                .as_object()
                .is_some_and(|days| !days.is_empty()));
            assert!(!result["projection"].is_null());
            assert_no_internal_data(&result);
            let (status, alternate) = setup.post(&alias(path), &request).await;
            assert_ok(status, &alternate);
            assert_eq!(result, alternate);
            let (status, _) = post(&setup.app, path, &request, None, None).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED);
            let other = setup.router("another-client");
            let (status, body) = post(&other, path, &request, Some("another-client"), None).await;
            assert_eq!(status, StatusCode::CONFLICT, "{body}");
            assert_eq!(body["error"]["code"], "CHART_INCOMPATIBLE");
            assert!(body.get("facts").is_none());
        }
    }
}

#[tokio::test]
async fn horoscope_rejects_mismatched_selection_and_old_contract() {
    let setup = HttpSetup::new().await;
    let (daily, period) = requests(&setup, "traditional").await;
    for (path, request) in [(DAILY, daily), (PERIOD, period)] {
        let mut wrong = request.clone();
        wrong["selection"]["astrology_profile"] = json!("modern");
        let (status, body) = setup.post(path, &wrong).await;
        assert!(status.is_client_error(), "{status} {body}");
        let mut missing = request.clone();
        missing["selection"]
            .as_object_mut()
            .unwrap()
            .remove("astrology_profile");
        let (status, body) = setup.post(path, &missing).await;
        assert!(status.is_client_error(), "{status} {body}");
        let mut old = request["request"].clone();
        old["contract_version"] = json!("horoscope_calculation_request");
        let (status, body) = setup.post(path, &old).await;
        assert!(status.is_client_error(), "{status} {body}");
    }
}
#[tokio::test]
async fn premium_local_routes_keep_sky_fixed_for_paris_and_sydney() {
    use astral_calculator::features::horoscope::HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE;

    let setup = HttpSetup::new().await;
    let (daily, _) = requests(&setup, "traditional").await;
    let catalog = HoroscopeRepository::new(setup.pool.clone());
    let vectors: Value = serde_json::from_str(include_str!(
        "fixtures/calculation/horoscope_local_swiss.json"
    ))
    .unwrap();
    let mut results = Vec::new();
    for city in ["paris", "sydney"] {
        let location = &vectors["locations"][city];
        let plan = build_horoscope_daily_calculation_request_from_public(
            &catalog,
            HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE,
            &json!({"date":"2026-06-07","timezone":"UTC",
                "chart_calculation_id":daily["request"]["chart_calculation_id"],
                "location":{"latitude":location["latitude"],"longitude":location["longitude"]}}),
        )
        .await
        .unwrap();
        let mut plan = serde_json::to_value(plan).unwrap();
        let house = plan
            .as_object_mut()
            .unwrap()
            .remove("house_system_code")
            .unwrap();
        let request = json!({"contract_version":"horoscope_calculation_request_v2",
            "selection":daily["selection"],"request":plan,"house_system":house});
        let paths = setup
            .registry
            .validation_paths("horoscope_calculation_request_v2", &request);
        assert!(paths.is_empty(), "{city}: {paths:?}");
        let (status, response) = setup.post(DAILY, &request).await;
        assert_ok(status, &response);
        setup
            .registry
            .validate("horoscope_calculation_response_v2", &response)
            .unwrap();
        let (status, alternate) = setup.post(&alias(DAILY), &request).await;
        assert_ok(status, &alternate);
        assert!(response == alternate, "{city}: route parity");
        assert_eq!(
            response["projection"]["slots"].as_array().unwrap().len(),
            12
        );
        results.push(response);

        let mut missing = request.clone();
        missing["request"]
            .as_object_mut()
            .unwrap()
            .remove("location");
        let (status, body) = setup.post(DAILY, &missing).await;
        assert!(status.is_client_error(), "{status} {body}");
        let mut extra = request;
        extra["request"]["unexpected"] = json!(true);
        let (status, body) = setup.post(DAILY, &extra).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    }
    let slots = |result: &Value| {
        let days = result["facts"]["days"].as_object().unwrap();
        days.values()
            .flat_map(|day| day.as_object().unwrap().values())
            .flat_map(|instant| instant.as_object().unwrap().values())
            .cloned()
            .collect::<Vec<_>>()
    };
    let paris = slots(&results[0]);
    let sydney = slots(&results[1]);
    assert_eq!((paris.len(), sydney.len()), (12, 12));
    for (p, s) in paris.iter().zip(&sydney) {
        for field in [
            "instant_utc",
            "positions",
            "natal_targets",
            "sky_aspects",
            "natal_transits",
        ] {
            assert!(
                !p[field].is_null() && !s[field].is_null(),
                "missing {field}"
            );
            assert!(p[field] == s[field], "same sky: {field}");
        }
        assert_eq!(p["local_chart"]["angles"].as_array().unwrap().len(), 4);
        assert_eq!(s["local_chart"]["angles"].as_array().unwrap().len(), 4);
        assert!(
            p["local_chart"]["angles"] != s["local_chart"]["angles"],
            "local angles"
        );
    }
}
