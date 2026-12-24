mod gateway_horoscope_setup;

use axum::http::StatusCode;
use gateway_horoscope_setup::Harness;
use serde_json::{json, Value};

fn service(variant: &str, tier: &str) -> &'static str {
    match (variant, tier) {
        ("daily", "free") => astral_contracts::HOROSCOPE_FREE_DAILY_SERVICE_CODE,
        ("daily", "basic") => astral_contracts::HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE,
        ("daily", "premium") => {
            astral_contracts::HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE
        }
        ("period", "free") => astral_contracts::HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE,
        ("period", "basic") => astral_contracts::HOROSCOPE_BASIC_NEXT_7_DAYS_NATAL_SERVICE_CODE,
        ("period", "premium") => astral_contracts::HOROSCOPE_PREMIUM_NEXT_7_DAYS_NATAL_SERVICE_CODE,
        _ => unreachable!(),
    }
}

fn instants(facts: &Value) -> Vec<&Value> {
    facts["days"]
        .as_object()
        .expect("days by date")
        .values()
        .flat_map(|day| day.as_object().unwrap().values())
        .flat_map(|instant| instant.as_object().unwrap().values())
        .collect()
}

fn assert_facts(response: &Value, request: &Value, variant: &str, tier: &str) {
    let calculation = &response["calculation"];
    assert_eq!(
        calculation["contract_version"],
        if variant == "daily" {
            "horoscope_calculation_response_v2"
        } else {
            "horoscope_period_calculation_response_v2"
        }
    );
    let facts = &calculation["facts"];
    assert_eq!(facts["astrology_profile"], request["astrology_profile"]);
    assert_eq!(
        facts["reference_version_id"],
        request["reference_version_id"]
    );
    assert_instants(facts, variant, tier);
    if variant == "period" && tier == "basic" {
        assert_mars_uranus_witness(facts);
    }
    assert!(calculation["projection"].is_object());
}

async fn exercise_routes(variant: &str) {
    let harness = Harness::new().await;
    for school in ["traditional", "modern"] {
        let chart = harness.chart(school).await;
        {
            for tier in ["free", "basic", "premium"] {
                let path = format!("/v2/horoscope/{variant}/{tier}");
                let request = harness.request(school, &chart, variant, tier);
                let before = harness.renders();
                let (status, response) = harness.post(&path, &request).await;
                assert_eq!(
                    status,
                    StatusCode::OK,
                    "{path} {school}: {:?}",
                    response.get("error")
                );
                assert_eq!(harness.renders(), before + 1);
                assert_response(&response, &request, variant, tier);
            }
        }
        let other = if school == "traditional" {
            "modern"
        } else {
            "traditional"
        };
        let request = harness.request(other, &chart, "daily", "basic");
        let before = harness.renders();
        let (status, body) = harness.post("/v2/horoscope/daily/basic", &request).await;
        assert_eq!(status, StatusCode::CONFLICT, "{body}");
        assert_eq!(harness.renders(), before);
    }
    assert_eq!(harness.leaks(), 0);
}

#[tokio::test]
async fn premium_local_geography_changes_houses_and_preserves_sky() {
    let harness = Harness::new().await;
    let chart = harness.chart("traditional").await;
    let mut request = harness.request("traditional", &chart, "daily", "premium");
    let (status, paris) = harness.post("/v2/horoscope/daily/premium", &request).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "error {:?}, renders {}",
        paris.get("error"),
        harness.renders()
    );
    request["location"] = json!({"latitude": -33.8688, "longitude": 151.2093, "label": "Sydney"});
    let (status, sydney) = harness.post("/v2/horoscope/daily/premium", &request).await;
    assert_eq!(status, StatusCode::OK, "{:?}", sydney.get("error"));
    assert_facts(&sydney, &request, "daily", "premium");
    let a = instants(&paris["calculation"]["facts"]);
    let b = instants(&sydney["calculation"]["facts"]);
    assert_eq!(a.len(), b.len());
    for (left, right) in a.iter().zip(b.iter()) {
        assert_eq!(left["instant_utc"], right["instant_utc"]);
        assert_eq!(left["positions"], right["positions"]);
        assert_eq!(left["sky_aspects"], right["sky_aspects"]);
        assert_eq!(left["natal_transits"], right["natal_transits"]);
        assert_ne!(left["local_chart"], right["local_chart"]);
    }
    assert_eq!(harness.leaks(), 0);
}

#[tokio::test]
async fn legacy_malformed_and_wrong_tier_are_refused_before_rendering() {
    let harness = Harness::new().await;
    let chart = harness.chart("traditional").await;
    let request = harness.request("traditional", &chart, "daily", "basic");
    let mut legacy = request.clone();
    legacy["request_contract_version"] = json!("horoscope_basic_daily_natal_request_v2");
    let mut malformed = request.clone();
    malformed["reference_version_id"] = json!("invalid");
    let before = harness.renders();
    for (body, expected) in [
        (legacy, StatusCode::UNPROCESSABLE_ENTITY),
        (malformed, StatusCode::BAD_REQUEST),
    ] {
        let (status, result) = harness.post("/v2/horoscope/daily/basic", &body).await;
        assert_eq!(status, expected, "{result}");
        if expected == StatusCode::UNPROCESSABLE_ENTITY {
            assert_eq!(result["error"]["code"], "CONTRACT_MIGRATION_REQUIRED");
            let message = result["error"]["message"].as_str().unwrap();
            assert!(message.contains("horoscope_basic_daily_natal_request_v3"));
            assert!(!message.contains("natal_reading_request_v3"));
        }
    }
    let (status, result) = harness.post("/v2/horoscope/daily/free", &request).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{result}");
    assert_eq!(harness.renders(), before);
    assert_eq!(harness.leaks(), 0);
}

fn assert_instants(facts: &Value, variant: &str, tier: &str) {
    let instants = instants(facts);
    let expected = match (variant, tier) {
        ("daily", "premium") => 12,
        ("daily", "basic") => 3,
        ("daily", _) => 1,
        ("period", "premium") => 28,
        ("period", _) => 7,
        _ => unreachable!(),
    };
    assert_eq!(instants.len(), expected, "{variant} {tier}");
    for instant in instants {
        assert_transit_bodies(instant);
        assert_eq!(instant["natal_targets"].as_array().unwrap().len(), 14);
        assert!(instant["sky_aspects"].is_array());
        assert!(instant["natal_transits"].is_array());
        assert!(instant["instant_utc"].as_str().unwrap().ends_with('Z'));
        if variant == "daily" && tier == "premium" {
            let local = &instant["local_chart"];
            assert_eq!(local["angles"].as_array().unwrap().len(), 4);
            assert_eq!(local["house_cusps"].as_array().unwrap().len(), 12);
            assert!(!instant["local_house_placements"]
                .as_array()
                .unwrap()
                .is_empty());
        }
    }
}

#[tokio::test]
async fn another_secret_cannot_read_the_same_chart() {
    let harness = Harness::new().await;
    let chart = harness.chart("traditional").await;
    let request = harness.request("traditional", &chart, "daily", "basic");
    let before = harness.renders();
    let (status, body) = harness
        .post_with_secret(
            "/v2/horoscope/daily/basic",
            &request,
            "fedcba9876543210fedcba9876543210",
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{:?}", body.get("error"));
    assert_eq!(harness.renders(), before);
    assert_eq!(harness.leaks(), 0);
}

#[tokio::test]
async fn daily_routes_preserve_both_schools() {
    exercise_routes("daily").await;
}

#[tokio::test]
async fn period_routes_preserve_both_schools() {
    exercise_routes("period").await;
}

fn assert_mars_uranus_witness(facts: &Value) {
    let first = instants(facts).into_iter().next().unwrap();
    assert_eq!(first["instant_utc"], "2026-06-07T10:00:00Z");
    let position_id = |field: &str, code: &str| {
        first[field]
            .as_array()
            .unwrap()
            .iter()
            .find(|position| position["position"]["object_code"] == code)
            .unwrap()["position"]["chart_object_id"]
            .clone()
    };
    let mars = position_id("positions", "mars");
    let uranus = position_id("natal_targets", "uranus");
    let square = first["natal_transits"]
        .as_array()
        .unwrap()
        .iter()
        .find(|aspect| {
            let id = aspect["aspect_id"].as_i64().unwrap().to_string();
            aspect["source_id"] == mars
                && aspect["target_id"] == uranus
                && facts["aspect_codes"][id] == "square"
        })
        .expect("Mars square natal Uranus");
    assert!((square["orb_deg"].as_f64().unwrap() - 0.312512).abs() < 0.00001);
}

fn assert_transit_bodies(instant: &Value) {
    let mut codes = instant["positions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["position"]["object_code"].as_str().unwrap())
        .collect::<Vec<_>>();
    codes.sort_unstable();
    assert_eq!(codes, ["mars", "moon", "venus"]);
}

fn assert_response(response: &Value, request: &Value, variant: &str, tier: &str) {
    assert_eq!(
        response["metadata"]["contract_version"],
        "horoscope_reading_response_v3"
    );
    assert_eq!(response["metadata"]["product_code"], service(variant, tier));
    assert_eq!(response["metadata"]["variant"], variant);
    assert!(response["llm_request"].is_object());
    assert_eq!(
        response["llm_request"]["service_code"],
        service(variant, tier)
    );
    assert_eq!(response["reading"]["service_code"], service(variant, tier));
    assert_facts(response, request, variant, tier);
}
