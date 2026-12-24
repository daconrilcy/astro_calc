mod gateway_natal_logging;
mod gateway_natal_setup;
mod gateway_natal_stale;
mod gateway_natal_windows;

use axum::http::StatusCode;
use serde_json::json;

use gateway_natal_setup::{key, validate_schema, Harness, SECRET};

#[tokio::test]
async fn failed_and_malformed_readings_do_not_expose_upstream_diagnostics() {
    let harness = Harness::new().await;
    let mut request = harness.request("modern");
    request["birth"]["date"] = json!("1990-06-15");
    request["birth"]["precision"]["time"] = json!("14:30:00");
    let mut contaminated = json!({
        "status":"success", "run_id":"run",
        "reading": {
            "schema_version":"natal_reading_v1", "language":"fr", "reading_type":"natal",
            "summary":{"title":"Lecture", "short_text":"Texte", "internal":"private diagnostic"},
            "chapters":[], "legal":{"disclaimer":"Recette"},
            "quality":{"used_provider":"fake", "used_model":"fake", "generation_mode":"single_pass",
                "prompt_family":"test", "prompt_version":"v1", "astro_contract_version":"v2", "fallback_used":false}
        }
    });
    let mut wrong_version = contaminated.clone();
    wrong_version["reading"]["summary"]
        .as_object_mut()
        .unwrap()
        .remove("internal");
    wrong_version["reading"]["schema_version"] = json!("obsolete");
    contaminated["reading"]["summary"]["internal"] = json!("private diagnostic");
    for upstream in [
        json!({"status":"failed", "run_id":"run", "error":{"code":"INVALID_INPUT", "message":"private diagnostic", "details":{"secret":"private diagnostic"}}}),
        json!({"status":"safety_rejected", "run_id":"run", "error":{"message":"private diagnostic"}}),
        json!({"status":"success", "run_id":"run", "reading":{"internal":"private diagnostic"}}),
        json!({"status":"success", "run_id":"run", "reading":null}),
        contaminated,
        wrong_version,
        json!([]),
    ] {
        harness.override_reading(upstream);
        let (status, response) = harness
            .post("/v2/natal/full/basic", &request, &key(), SECRET, false)
            .await;
        assert_eq!(status, StatusCode::BAD_GATEWAY);
        assert_eq!(response["error"]["code"], "UPSTREAM_FAILURE");
        assert!(!response.to_string().contains("private diagnostic"));
        assert!(response.get("reading").is_none());
    }
}

#[tokio::test]
async fn all_natal_routes_preserve_school_facts_and_reading_contract() {
    let harness = Harness::new().await;
    for school in ["traditional", "modern"] {
        let request = harness.request(school);
        validate_schema("natal_reading_request_v3.schema.json", &request);
        for variant in ["full", "simplified"] {
            for tier in ["free", "basic", "premium"] {
                for inspect in [false, true] {
                    let path = format!(
                        "/v2/natal/{variant}/{tier}{}",
                        if inspect { "/inspect" } else { "" }
                    );
                    let before = harness.calls();
                    let prepared = harness.preparations();
                    let (status, response) =
                        harness.post(&path, &request, &key(), SECRET, false).await;
                    assert_eq!(status, StatusCode::OK, "{path}: {response}");
                    validate_schema("natal_reading_response_v3.schema.json", &response);
                    assert_eq!(
                        response["metadata"]["product_code"],
                        format!("natal_{variant}_{tier}")
                    );
                    assert_eq!(
                        response["metadata"]["contract_version"],
                        "natal_reading_response_v3"
                    );
                    assert_eq!(
                        response["reading_status"],
                        if inspect { "inspection" } else { "available" }
                    );
                    assert_eq!(harness.calls() - before, usize::from(!inspect));
                    assert_eq!(harness.preparations() - prepared, usize::from(!inspect));
                    let llm_request = if inspect {
                        response["llm_request"].clone()
                    } else {
                        harness.last_request().unwrap()
                    };
                    let audience = match tier {
                        "free" => "beginner",
                        "basic" => "intermediate",
                        _ => "expert",
                    };
                    assert_eq!(llm_request["product_context"]["audience_level"], audience);
                    let calculation = &response["calculation"];
                    let facts = &calculation["facts"];
                    if variant == "full" {
                        assert_eq!(facts["provenance"]["astrology_profile"], school);
                        assert_eq!(facts["positions"].as_array().unwrap().len(), 14);
                        assert!(!facts["aspects"].as_array().unwrap().is_empty());
                        let audit = &calculation["audit_payload"]["payload"];
                        assert_eq!(
                            llm_request["astro_result"]["data"]["chart_emphasis"]
                                ["dominant_houses"],
                            audit["chart_emphasis"]["dominant_houses"]
                        );
                        assert!(!audit["chart_emphasis"]["dominant_houses"]
                            .as_array()
                            .unwrap()
                            .is_empty());
                    } else {
                        assert_eq!(
                            calculation["response_contract_version"],
                            "astro_simplified_natal_response_v2"
                        );
                        assert_eq!(facts["scope"], "angular");
                        let data = &facts["data"];
                        assert_eq!(data["provenance"]["astrology_profile"], school);
                        assert_eq!(
                            data["dictionary"]["profile"]["reference_version_id"],
                            request["reference_version_id"]
                        );
                        let payload = &calculation["simplified_payload"]["payload"];
                        assert!(!payload["planets"].as_object().unwrap().is_empty());
                        let signs = calculation["sign_facts"].as_array().unwrap();
                        assert!(!signs.is_empty());
                        assert_eq!(payload["facts"], calculation["sign_facts"]);
                        assert!(
                            signs
                                .iter()
                                .all(|fact| fact["reliability"]
                                    == "calculated_from_declared_datetime")
                        );
                    }
                    if inspect {
                        assert!(response["llm_request"].is_object());
                        assert!(response.get("reading").is_none());
                    } else {
                        assert!(response["reading"].is_object());
                        assert!(response.get("llm_request").is_none());
                    }
                }
            }
        }
    }
}

#[tokio::test]
async fn public_errors_keep_calculator_diagnostics_and_never_generate() {
    let harness = Harness::new().await;
    let request = harness.request("traditional");
    let path = "/v2/natal/full/basic";
    let mut legacy = request.clone();
    legacy.as_object_mut().unwrap().remove("astrology_profile");
    legacy["request_contract_version"] = json!("natal_reading_request_v2");
    let (status, body) = harness.post(path, &legacy, &key(), SECRET, false).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(
        body["error"]["code"], "CONTRACT_MIGRATION_REQUIRED",
        "{body}"
    );

    let mut malformed = request.clone();
    malformed["birth"]["precision"] = json!({"precision":"exact", "time":3});
    let (status, body) = harness.post(path, &malformed, &key(), SECRET, false).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    let mut invalid = request;
    invalid["birth"]["location"]["latitude"] = json!(91);
    let (status, body) = harness.post(path, &invalid, &key(), SECRET, false).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["code"], "INVALID_LOCATION", "{body}");
    assert_eq!(harness.calls(), 0);
}

#[tokio::test]
async fn missing_or_unknown_school_is_never_defaulted() {
    let harness = Harness::new().await;
    for school in [None, Some("unknown")] {
        let mut request = harness.request("traditional");
        if let Some(school) = school {
            request["astrology_profile"] = json!(school);
        } else {
            request.as_object_mut().unwrap().remove("astrology_profile");
        }
        let (status, body) = harness
            .post("/v2/natal/simplified/free", &request, &key(), SECRET, false)
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    }
    assert_eq!(harness.calls(), 0);
}

#[tokio::test]
async fn audience_houses_explanations_and_simplified_filter_are_preserved() {
    let harness = Harness::new().await;
    let mut request = harness.request("modern");
    request["context"]["audience_level"] = json!("expert");
    request["context"]["target_language_code"] = json!("en");
    let (status, inspection) = harness
        .post(
            "/v2/natal/full/basic/inspect",
            &request,
            &key(),
            SECRET,
            false,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{inspection}");
    let llm = &inspection["llm_request"];
    assert_eq!(llm["product_context"]["audience_level"], "expert");
    assert_eq!(llm["product_context"]["user_language"], "en");
    let houses = llm
        .pointer("/astro_result/data/chart_emphasis/dominant_houses")
        .and_then(|v| v.as_array())
        .unwrap();
    assert!(!houses.is_empty());
    assert!(houses
        .iter()
        .all(|house| house["house_number"].as_i64().is_some()));
    assert_eq!(harness.preparations(), 0);
    assert_eq!(harness.calls(), 0);

    let (status, response) = harness
        .post("/v2/natal/full/basic", &request, &key(), SECRET, false)
        .await;
    assert_eq!(status, StatusCode::OK, "{response}");
    assert_eq!(response["explanations"]["status"], "complete");
    let generated = harness.last_request().unwrap();
    assert_eq!(
        generated.pointer("/astro_result/data/neutral_explanations/_type"),
        Some(&json!("neutral_natal_explanations"))
    );
    assert_eq!(harness.preparations(), 1);
    assert_eq!(harness.calls(), 1);

    let (status, response) = harness
        .post(
            "/v2/natal/simplified/premium/inspect",
            &request,
            &key(),
            SECRET,
            false,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{response}");
    let controls = &response["calculation"]["llm_payload"];
    let allowed = controls["allowed_fact_codes"].as_array().unwrap();
    let blocked = controls["blocked_interpretation_fact_codes"]
        .as_array()
        .unwrap();
    let original = response["calculation"]["simplified_payload"]["payload"]["facts"]
        .as_array()
        .unwrap();
    let expected: Vec<_> = original
        .iter()
        .filter(|fact| {
            let code = json!(format!("{}.sign", fact["object_code"].as_str().unwrap()));
            allowed.contains(&code) && !blocked.contains(&code)
        })
        .cloned()
        .collect();
    assert_eq!(
        response["llm_request"]["astro_result"]["data"]["facts"],
        json!(expected)
    );
    assert_eq!(harness.preparations(), 1);
    assert_eq!(harness.calls(), 1);
}

#[tokio::test]
async fn explanation_failure_is_unavailable_without_leaking_upstream_text() {
    let harness = Harness::new().await;
    harness.fail_preparation();
    let (status, response) = harness
        .post(
            "/v2/natal/full/free",
            &harness.request("traditional"),
            &key(),
            SECRET,
            false,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{response}");
    assert_eq!(response["explanations"]["status"], "unavailable");
    assert!(!response.to_string().contains("private upstream failure"));
    let generated = harness.last_request().unwrap();
    assert_eq!(
        generated.pointer("/astro_result/data/neutral_explanations/_type"),
        Some(&json!("neutral_natal_explanations"))
    );
    assert!(!generated.to_string().contains("private upstream failure"));
    assert_eq!(harness.preparations(), 1);
    assert_eq!(harness.calls(), 1);
}
