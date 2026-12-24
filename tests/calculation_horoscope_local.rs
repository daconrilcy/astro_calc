use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use astral_calculator::astrology::profile::ProfileContext;
use astral_calculator::domain::CalculationProfileSnapshot;
use astral_calculator::features::horoscope::{
    build_horoscope_daily_calculation_request_from_public, HoroscopeCalculationRequest,
    HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE,
};
use axum::{
    body::Body,
    extract::State,
    http::{Request, StatusCode},
    routing::post,
    Json, Router,
};
use jsonschema::JSONSchema;
use serde_json::{json, Value};
use tower::ServiceExt;

use super::calculation_horoscope_instants::Setup;

const ROUTE: &str = "/candidate/horoscope/premium";
const VECTORS: &str = include_str!("fixtures/calculation/horoscope_local_swiss.json");
const SCHEMA: &str =
    include_str!("../contracts/calculator/horoscope_calculation_response_v2.schema.json");

async fn premium_request(
    setup: &Setup,
    payload: &Value,
) -> Result<HoroscopeCalculationRequest, String> {
    build_horoscope_daily_calculation_request_from_public(
        &setup.catalog,
        HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE,
        payload,
    )
    .await
}

async fn candidate(
    State(setup): State<Arc<Setup>>,
    Json(payload): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let result: Result<Value, String> = async {
        let request = premium_request(&setup, &payload)
            .await
            .map_err(|e| e.to_string())?;
        let offsets = HashMap::new();
        let facts = setup
            .context
            .calculate_daily_facts(&request, &offsets)
            .await
            .map_err(|e| e.to_string())?;
        let response = facts
            .project_daily(&request, &offsets)
            .map_err(|e| e.to_string())?;
        Ok(json!({
            "contract_version": "horoscope_calculation_response_v2",
            "facts": facts,
            "projection": response
        }))
    }
    .await;
    match result {
        Ok(value) => (StatusCode::OK, Json(value)),
        Err(error) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({"error": error})),
        ),
    }
}

fn payload(setup: &Setup, latitude: f64, longitude: f64) -> Value {
    json!({
        "date": "2026-06-07", "timezone": "UTC",
        "chart_calculation_id": setup.context.chart_id().to_string(),
        "location": {"latitude": latitude, "longitude": longitude}
    })
}

async fn post_candidate(app: &Router, payload: Value) -> (StatusCode, Value) {
    let request = Request::post(ROUTE)
        .header("content-type", "application/json")
        .body(Body::from(payload.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, serde_json::from_slice(&body).unwrap())
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("numeric vector")
}

fn close(actual: f64, expected: f64) {
    let distance = ((actual - expected + 180.0).rem_euclid(360.0) - 180.0).abs();
    assert!(
        distance < 1e-7,
        "{actual} != {expected} (distance {distance})"
    );
}

fn array(value: &Value) -> &[Value] {
    value.as_array().expect("array")
}

fn field<'a>(values: &'a Value, key: &str, code: &str) -> &'a Value {
    let matches: Vec<_> = array(values).iter().filter(|v| v[key] == code).collect();
    assert_eq!(matches.len(), 1, "{key}={code}");
    matches[0]
}

fn sector(longitude: f64, cusps: &[Value]) -> i64 {
    for index in 0..12 {
        let start = number(&cusps[index]);
        let end = number(&cusps[(index + 1) % 12]);
        if (longitude - start).rem_euclid(360.0) < (end - start).rem_euclid(360.0) {
            return index as i64 + 1;
        }
    }
    panic!("invalid Swiss cusp partition")
}

type ActivationKey = (String, String, String);
type Activations = BTreeMap<ActivationKey, (f64, f64, i32)>;

fn expected_activations(
    facts: &Value,
    vector: &Value,
    profile: &CalculationProfileSnapshot,
) -> Activations {
    let mut result = BTreeMap::new();
    let angles = vector["angles"].as_object().unwrap();
    let bodies = vector["positions"].as_object().unwrap();
    for (body, longitude) in bodies {
        let source = array(&facts["positions"])
            .iter()
            .find(|p| p["position"]["object_code"] == *body)
            .unwrap()["position"]["chart_object_id"]
            .as_i64()
            .unwrap() as i32;
        for (angle, angle_longitude) in angles {
            let target = array(&facts["natal_targets"])
                .iter()
                .find(|p| p["position"]["object_code"] == *angle)
                .unwrap()["position"]["chart_object_id"]
                .as_i64()
                .unwrap() as i32;
            let separation =
                ((number(longitude) - number(angle_longitude) + 180.0).rem_euclid(360.0) - 180.0)
                    .abs();
            for aspect in &profile.aspects {
                let (rule, limit) = super::calculation_horoscope_transits::oracle_rule(
                    profile,
                    ProfileContext::SkyToSky,
                    aspect.aspect_id,
                    source,
                    target,
                );
                let orb = (separation - aspect.angle).abs();
                if orb <= limit {
                    result.insert(
                        (body.clone(), angle.clone(), aspect.code.clone()),
                        (orb, limit, rule),
                    );
                }
            }
        }
    }
    result
}

fn assert_activations(actual: &[Value], expected: Activations) {
    assert_eq!(actual.len(), expected.len());
    let mut seen = std::collections::BTreeSet::new();
    for item in actual {
        let key = (
            item["source"].as_str().unwrap().to_owned(),
            item["angle"].as_str().unwrap().to_owned(),
            item["aspect"].as_str().unwrap().to_owned(),
        );
        assert!(seen.insert(key.clone()));
        let (orb, limit, rule) = expected.get(&key).expect("unexpected activation");
        close(number(&item["orb_deg"]), *orb);
        close(number(&item["limit_deg"]), *limit);
        assert_eq!(item["rule_id"], *rule);
        assert!(!item["evidence_key"].as_str().unwrap().is_empty());
    }
}

fn assert_geometry(slot: &Value, vector: &Value, location: &Value, system: &str) {
    let chart = &slot["local_chart"];
    assert_eq!(chart["latitude"], location["latitude"]);
    assert_eq!(chart["longitude"], location["longitude"]);
    assert_eq!(chart["house_system_code"], system);
    let actual_utc: chrono::DateTime<chrono::Utc> =
        chart["instant_utc"].as_str().unwrap().parse().unwrap();
    let expected_utc: chrono::DateTime<chrono::Utc> =
        vector["utc"].as_str().unwrap().parse().unwrap();
    assert_eq!(actual_utc, expected_utc);
    let cusps = array(&vector["cusps"]);
    let actual_cusps = array(&chart["house_cusps"]);
    assert_eq!(actual_cusps.len(), 12);
    for (index, cusp) in cusps.iter().enumerate() {
        let found: Vec<_> = actual_cusps
            .iter()
            .filter(|v| v["house_number"] == index + 1)
            .collect();
        assert_eq!(found.len(), 1);
        close(number(&found[0]["longitude_deg"]), number(cusp));
    }
    assert_eq!(array(&chart["angles"]).len(), 4);
    for (code, longitude) in vector["angles"].as_object().unwrap() {
        let angle = field(&chart["angles"], "object_code", code);
        close(number(&angle["longitude_deg"]), number(longitude));
    }
    assert_eq!(array(&slot["local_house_placements"]).len(), 3);
    for (code, longitude) in vector["positions"].as_object().unwrap() {
        let placement = field(&slot["local_house_placements"], "object", code);
        close(number(&placement["longitude_deg"]), number(longitude));
        assert_eq!(placement["local_house"], sector(number(longitude), cusps));
    }
}

fn assert_slot_facts(slot: &Value, vector: &Value) {
    for position in array(&slot["positions"]) {
        let position = &position["position"];
        let code = position["object_code"].as_str().unwrap();
        close(
            number(&position["longitude_deg"]),
            number(&vector["positions"][code]),
        );
    }
    assert_eq!(array(&slot["positions"]).len(), 3);
}

fn ordered_slots(facts: &Value) -> Vec<&Value> {
    facts["days"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|day| day.as_object().unwrap().values())
        .flat_map(|instant| instant.as_object().unwrap().values())
        .collect()
}

async fn verify_location(
    setup: &Setup,
    app: &Router,
    location: &Value,
    schema: &JSONSchema,
) -> (Value, Vec<Value>) {
    let input = payload(
        setup,
        number(&location["latitude"]),
        number(&location["longitude"]),
    );
    let (status, response) = post_candidate(app, input.clone()).await;
    assert_eq!(status, StatusCode::OK, "{response}");
    if let Err(errors) = schema.validate(&response) {
        panic!("schema: {:?}", errors.collect::<Vec<_>>());
    }
    let request = premium_request(setup, &input).await.unwrap();
    let pool = sqlx::PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let identity: (String, String) = sqlx::query_as("SELECT current_database(), current_schema()")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        identity.0,
        std::env::var("ASTRAL_CALCULATION_TEST_DATABASE").unwrap()
    );
    assert_eq!(identity.1, "public");
    let runtime = astral_calculator::runtime::build_runtime_service(
        pool,
        astral_calculator::astrology::ephemeris::SwissEphemerisEngine::new(
            std::env::var_os("ASTRAL_EPHEMERIS_PATH").unwrap(),
        ),
        astral_calculator::domain::RuntimeOptions::default(),
    );
    let selection = astral_calculator::domain::CandidateSelection {
        astrology_profile: astral_calculator::domain::AstrologyProfile::Traditional,
        reference_version_id: setup.context.profile().profile.reference_version_id,
        interpretation_profile_code: Some("natal_basic".into()),
        predictive_profile_code: Some("daily".into()),
    };
    let served = runtime
        .calculate_candidate_daily(
            astral_calculator::domain::CandidateRequest {
                subject_label: None,
                selection,
                input: request.clone(),
            },
            &HashMap::new(),
            "p7-plan",
        )
        .await
        .unwrap();
    assert_eq!(serde_json::to_value(served).unwrap(), response);
    let response = response["projection"].clone();
    let facts = setup
        .context
        .calculate_daily_facts(&request, &HashMap::new())
        .await
        .unwrap();
    let facts = serde_json::to_value(facts).unwrap();
    let slots = ordered_slots(&facts);
    let vectors = array(&location["slots"]);
    assert_eq!(slots.len(), 12);
    assert_eq!(array(&response["slots"]).len(), 12);
    let mut activations = 0;
    let mut transits = 0;
    for ((slot, vector), projected) in slots.iter().zip(vectors).zip(array(&response["slots"])) {
        assert_slot_facts(slot, vector);
        assert_geometry(projected, vector, location, "placidus");
        let expected = expected_activations(slot, vector, setup.context.profile());
        activations += expected.len();
        transits += array(&slot["natal_transits"]).len();
        assert_activations(array(&projected["angle_activations"]), expected);
        assert_eq!(
            array(&projected["transits_to_natal"]).len(),
            array(&slot["natal_transits"]).len()
        );
    }
    assert_eq!(transits, 42);
    assert_eq!(
        activations,
        if number(&location["latitude"]) > 0.0 {
            11
        } else {
            9
        }
    );
    (
        response,
        slots.into_iter().map(|slot| (*slot).clone()).collect(),
    )
}

#[tokio::test]
async fn premium_local_http_matches_swiss_and_keeps_natal_and_sky_fixed() {
    let setup = Arc::new(Setup::new().await);
    let app = Router::new()
        .route(ROUTE, post(candidate))
        .with_state(setup.clone());
    let vectors: Value = serde_json::from_str(VECTORS).unwrap();
    let schema = JSONSchema::compile(&serde_json::from_str(SCHEMA).unwrap()).unwrap();
    let (paris, paris_facts) =
        verify_location(&setup, &app, &vectors["locations"]["paris"], &schema).await;
    let (sydney, sydney_facts) =
        verify_location(&setup, &app, &vectors["locations"]["sydney"], &schema).await;
    for (p, s) in paris_facts.iter().zip(&sydney_facts) {
        assert_eq!(p["positions"], s["positions"]);
        assert_eq!(p["natal_targets"], s["natal_targets"]);
        assert_eq!(p["natal_transits"], s["natal_transits"]);
        assert_eq!(p["sky_aspects"], s["sky_aspects"]);
    }
    for (p, s) in array(&paris["slots"]).iter().zip(array(&sydney["slots"])) {
        for key in [
            "sky_snapshot",
            "moon_context",
            "transits_to_natal",
            "current_sky_aspects",
            "natal_house_activations",
        ] {
            assert_eq!(p[key], s[key], "{key}");
        }
        assert_ne!(p["local_chart"], s["local_chart"]);
    }
    let mut absent = payload(&setup, 48.8566, 2.3522);
    absent.as_object_mut().unwrap().remove("location");
    assert_eq!(
        post_candidate(&app, absent).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        post_candidate(&app, payload(&setup, 69.6492, 18.9553))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[tokio::test]
async fn premium_local_whole_sign_uses_requested_partition() {
    let setup = Setup::new().await;
    let vectors: Value = serde_json::from_str(VECTORS).unwrap();
    let location = &vectors["locations"]["paris_whole_sign"];
    let mut request = premium_request(&setup, &payload(&setup, 48.8566, 2.3522))
        .await
        .unwrap();
    request.house_system_code = Some("whole_sign".into());
    let context = setup.context_with_house("whole_sign").await;
    let facts = context
        .calculate_daily_facts(&request, &HashMap::new())
        .await
        .unwrap();
    let projected =
        serde_json::to_value(facts.project_daily(&request, &HashMap::new()).unwrap()).unwrap();
    let facts = serde_json::to_value(facts).unwrap();
    for ((slot, vector), response) in ordered_slots(&facts)
        .iter()
        .zip(array(&location["slots"]))
        .zip(array(&projected["slots"]))
    {
        assert_geometry(response, vector, location, "whole_sign");
        assert_activations(
            array(&response["angle_activations"]),
            expected_activations(slot, vector, context.profile()),
        );
    }
    request.house_system_code = Some("unknown".into());
    assert!(context
        .calculate_daily_facts(&request, &HashMap::new())
        .await
        .is_err());
}
