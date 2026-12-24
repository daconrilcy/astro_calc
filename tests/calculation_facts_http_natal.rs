use astral_calculator::application::calculation_references::load_calculation_profile;
use astral_calculator::infra::db::reference_repository::ReferenceRepository;
use axum::http::StatusCode;
use serde_json::{json, Value};

use super::calculation_facts_http::{
    alias, assert_no_internal_data, assert_ok, post, HttpSetup, FACTS, NATAL, SIMPLIFIED,
};
use super::{calculation_facts_client, calculation_facts_oracle};

#[tokio::test]
async fn numeric_coordinates_are_business_errors_and_strings_are_structural_errors() {
    let setup = HttpSetup::new().await;
    for (path, simplified) in [(NATAL, false), (SIMPLIFIED, true)] {
        let valid = setup.natal("traditional", simplified);
        let version = valid["request_contract_version"].as_str().unwrap();
        for field in ["latitude_deg", "longitude_deg"] {
            for (value, status, code) in [
                (
                    json!(if field == "latitude_deg" { 91 } else { 181 }),
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "INVALID_LOCATION",
                ),
                (
                    json!("91"),
                    StatusCode::BAD_REQUEST,
                    "INVALID_REQUEST_STRUCTURE",
                ),
            ] {
                let mut input = valid.clone();
                input["request"]["input"]["location"][field] = value;
                let (actual, body) = setup.post(path, &input).await;
                assert_eq!(actual, status, "{body}");
                assert_eq!(body["error"]["code"], code, "{body}");
                let envelope = json!({"schema_version":version,"payload":input});
                let (actual, body) = setup
                    .post("/v1/internal/calculations/validate", &envelope)
                    .await;
                assert_eq!(actual, status, "{body}");
                assert_eq!(body["error"]["code"], code, "{body}");
            }
        }
    }
}

#[tokio::test]
async fn natal_routes_preserve_all_facts_across_profiles_and_projections() {
    let setup = HttpSetup::new().await;
    let refs = ReferenceRepository::new(setup.pool.clone());
    let mut measurements = Vec::new();
    for school in ["traditional", "modern"] {
        let request = setup.natal(school, false);
        let (status, facts) = setup.post(FACTS, &request).await;
        assert_ok(status, &facts);
        setup.registry.validate("natal_facts_v1", &facts).unwrap();
        calculation_facts_client::assert_resolvable(&facts);
        let profile = load_calculation_profile(&refs, setup.version, school)
            .await
            .unwrap();
        calculation_facts_oracle::assert_aspects(&facts, &profile);
        assert_no_internal_data(&facts);
        let mut projections = Vec::new();
        for level in ["compact", "expert"] {
            let mut input = request.clone();
            input["projection_level"] = json!(level);
            let (status, response) = setup.post(NATAL, &input).await;
            assert_ok(status, &response);
            setup
                .registry
                .validate("astro_engine_response_v2", &response)
                .unwrap();
            assert_eq!(
                response["response_contract_version"],
                "astro_engine_response_v2"
            );
            assert_eq!(response["facts"], facts);
            assert_no_internal_data(&response);
            let (status, other) = setup.post(&alias(NATAL), &input).await;
            assert_ok(status, &other);
            assert_eq!(other["facts"], facts);
            assert_eq!(other["llm_payload"], response["llm_payload"]);
            projections.push(response["llm_payload"].clone());
        }
        assert_ne!(projections[0], projections[1]);
        let (status, reread) = setup.post(FACTS, &request).await;
        assert_ok(status, &reread);
        assert_eq!(facts, reread);
        measurements.push(facts);
    }
    let first = measurements[0]["positions"].as_array().unwrap();
    let second = measurements[1]["positions"].as_array().unwrap();
    assert_eq!(first.len(), second.len());
    for (a, b) in first.iter().zip(second) {
        for field in [
            "object_code",
            "longitude_deg",
            "latitude_deg",
            "altitude_deg",
            "apparent_speed_deg_per_day",
            "sign_id",
            "house_id",
            "house_number",
            "motion_state_id",
            "horizon_position_id",
            "is_visible",
        ] {
            assert!(
                a[field] == b[field],
                "{}: {field}",
                a["object_code"].as_str().unwrap()
            );
        }
    }
    assert_ne!(measurements[0]["geometry"], measurements[1]["geometry"]);
}

#[tokio::test]
async fn routes_reject_legacy_missing_profile_and_invalid_fields() {
    let setup = HttpSetup::new().await;
    let input = setup.natal("traditional", false);
    for path in [NATAL, SIMPLIFIED, FACTS] {
        let (status, body) = post(&setup.app, path, &input, None, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
        let (status, body) = post(&setup.app, path, &input, Some("wrong-key"), None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    }
    for bad in [
        {
            let mut v = input.clone();
            v["request_contract_version"] = json!("astro_engine_request_v1");
            v
        },
        {
            let mut v = input.clone();
            v["request"]["selection"]
                .as_object_mut()
                .unwrap()
                .remove("astrology_profile");
            v
        },
        {
            let mut v = input.clone();
            v["unexpected"] = json!(true);
            v
        },
        {
            let mut v = input.clone();
            v["request"]["selection"]["unexpected"] = json!(true);
            v
        },
    ] {
        let (status, body) = setup.post(NATAL, &bad).await;
        assert!(status.is_client_error(), "{status} {body}");
        assert_no_internal_data(&body);
    }
    let mut unsupported = input.clone();
    unsupported["calculation_type"] = json!("synastry");
    let (status, body) = setup.post(NATAL, &unsupported).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let other = setup.router("other-technical-key");
    let (status, body) = post(&other, NATAL, &input, Some("wrong-key"), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
}

#[tokio::test]
async fn simplified_with_and_without_location_preserves_scope() {
    let setup = HttpSetup::new().await;
    for location in [true, false] {
        let mut input = setup.natal("modern", true);
        if !location {
            input["request"]["input"]["location"] = Value::Null;
        }
        let (status, result) = setup.post(SIMPLIFIED, &input).await;
        assert_ok(status, &result);
        setup
            .registry
            .validate("astro_simplified_natal_response_v2", &result)
            .unwrap();
        assert_eq!(
            result["response_contract_version"],
            "astro_simplified_natal_response_v2"
        );
        assert_eq!(
            result["facts"]["scope"],
            if location { "angular" } else { "sky" }
        );
        let (status, alias_result) = setup.post(&alias(SIMPLIFIED), &input).await;
        assert_ok(status, &alias_result);
        assert_eq!(result, alias_result);
        assert_no_internal_data(&result);
        if location {
            let full = setup.natal("modern", false);
            let (status, facts) = setup.post(FACTS, &full).await;
            assert_ok(status, &facts);
            assert_eq!(result["facts"]["data"], facts);
        } else {
            assert_eq!(result["facts"]["data"]["observed_seconds"], 1);
            assert!(result["sign_facts"]
                .as_array()
                .unwrap()
                .iter()
                .all(|fact| !["ascendant", "descendant", "mc", "ic"]
                    .contains(&fact["object_code"].as_str().unwrap())));
        }
    }
}

#[tokio::test]
async fn matrix_cases_and_equinox_are_measured_before_selection() {
    let setup = HttpSetup::new().await;
    let refs = ReferenceRepository::new(setup.pool.clone());
    let matrix: Value =
        serde_json::from_str(include_str!("fixtures/calculation/natal_matrix.json")).unwrap();
    for case in matrix["cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|case| ["C", "E", "G"].contains(&case["case"].as_str().unwrap()))
    {
        for school in ["traditional", "modern"] {
            let mut input = setup.natal(school, false);
            let birth = &mut input["request"]["input"];
            birth["date"] = case["date"].clone();
            birth["precision"]["time"] = case["time"].clone();
            birth["location"] = json!({"latitude_deg":case["location"]["latitude"], "longitude_deg":case["location"]["longitude"]});
            let (status, facts) = setup.post(FACTS, &input).await;
            assert_ok(status, &facts);
            calculation_facts_client::assert_resolvable(&facts);
            let profile = load_calculation_profile(&refs, setup.version, school)
                .await
                .unwrap();
            calculation_facts_oracle::assert_aspects(&facts, &profile);
        }
    }
}
#[tokio::test]
async fn equinox_crosses_zero_without_discontinuity() {
    let setup = HttpSetup::new().await;
    let mut longitudes = Vec::new();
    for time in ["00:00:00", "12:00:00"] {
        let mut input = setup.natal("traditional", false);
        input["request"]["input"]["date"] = json!("2024-03-20");
        input["request"]["input"]["precision"]["time"] = json!(time);
        let (status, facts) = setup.post(FACTS, &input).await;
        assert_ok(status, &facts);
        let sun = facts["positions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["object_code"] == "sun")
            .unwrap();
        longitudes.push(sun["longitude_deg"].as_f64().unwrap());
    }
    assert!(longitudes[0] > 359.0 && longitudes[0] < 360.0);
    assert!(longitudes[1] > 0.0 && longitudes[1] < 1.0);
    assert!((longitudes[1] - longitudes[0]).rem_euclid(360.0) < 0.6);
}

#[tokio::test]
async fn published_schemas_reject_extra_fields_and_wrong_response_shapes() {
    let setup = HttpSetup::new().await;
    let input = setup.natal("traditional", false);
    setup
        .registry
        .validate("astro_engine_request_v2", &input)
        .unwrap();
    let (status, response) = setup.post(NATAL, &input).await;
    assert_ok(status, &response);
    let mut extra = response.clone();
    extra["unrecognized"] = json!(1);
    assert!(setup
        .registry
        .validate("astro_engine_response_v2", &extra)
        .is_err());
    assert!(setup
        .registry
        .validate("calculation_progress_v1", &response)
        .is_err());
    let mut absent = response.clone();
    absent.as_object_mut().unwrap().remove("facts");
    assert!(setup
        .registry
        .validate("astro_engine_response_v2", &absent)
        .is_err());
    let mut wrong_school = input;
    wrong_school["request"]["selection"]["astrology_profile"] = json!("natal_basic");
    assert!(setup
        .registry
        .validate("astro_engine_request_v2", &wrong_school)
        .is_err());
    let (status, body) = setup.post(NATAL, &wrong_school).await;
    assert!(status.is_client_error(), "{status} {body}");
}
#[tokio::test]
async fn facade_outputs_validate_against_published_contracts() {
    use super::calculation_facts_setup::{projection, Setup};
    use astral_calculator_http::schema_registry::SchemaRegistry;

    let setup = Setup::new().await;
    let dir = std::path::PathBuf::from(std::env::var_os("ASTRAL_CALCULATOR_SCHEMAS_DIR").unwrap());
    let registry = SchemaRegistry::candidate_from_dir(&dir).unwrap();
    let options = projection(&format!("p8-schema-{}", uuid::Uuid::new_v4()), "basic");
    let request = setup.request("traditional");
    let facts = setup
        .facade
        .calculate_natal_candidate_facts(request.clone(), options.clone())
        .await
        .unwrap();
    let mut natal = serde_json::to_value(
        setup
            .facade
            .calculate_natal_candidate(request.clone(), options.clone(), "compact", None)
            .await
            .unwrap(),
    )
    .unwrap();
    natal["response_contract_version"] = json!("astro_engine_response_v2");
    let mut simplified_request = request;
    simplified_request.selection.interpretation_profile_code = Some("natal_simplified".into());
    let mut simplified = serde_json::to_value(
        setup
            .facade
            .calculate_simplified_candidate(simplified_request.clone(), options.clone())
            .await
            .unwrap(),
    )
    .unwrap();
    simplified["response_contract_version"] = json!("astro_simplified_natal_response_v2");
    simplified_request.input.location = None;
    let mut sky = serde_json::to_value(
        setup
            .facade
            .calculate_simplified_candidate(simplified_request, options)
            .await
            .unwrap(),
    )
    .unwrap();
    sky["response_contract_version"] = json!("astro_simplified_natal_response_v2");

    let mut failures = Vec::new();
    for (schema, value) in [
        ("natal_facts_v1", serde_json::to_value(facts).unwrap()),
        ("astro_engine_response_v2", natal),
        ("astro_simplified_natal_response_v2", simplified),
        ("astro_simplified_natal_response_v2", sky),
    ] {
        for path in registry
            .validation_paths(schema, &value)
            .into_iter()
            .take(6)
        {
            failures.push(format!("{schema}: {path}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
fn assert_local_schema_references(root: &Value, value: &Value) {
    match value {
        Value::Object(object) => {
            if let Some(reference) = object.get("$ref").and_then(Value::as_str) {
                let pointer = reference.strip_prefix('#').expect("local schema reference");
                assert!(
                    pointer.is_empty() || root.pointer(pointer).is_some(),
                    "{reference}"
                );
            }
            for child in object.values() {
                assert_local_schema_references(root, child);
            }
        }
        Value::Array(values) => {
            for child in values {
                assert_local_schema_references(root, child);
            }
        }
        _ => {}
    }
}

#[tokio::test]
async fn published_schemas_have_resolvable_local_references() {
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;

    let setup = HttpSetup::new().await;
    for version in ["astro_engine_response_v2", "natal_facts_v1"] {
        let response = setup
            .app
            .clone()
            .oneshot(
                Request::get(format!("/v1/schemas/{version}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let schema: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(schema["title"], version);
        assert_local_schema_references(&schema, &schema);
    }
}
