use super::*;

#[test]
fn period_days_without_selected_transits_keep_their_dates_without_evidence() {
    for fixture in [
        "tests/golden/horoscope_period_calculation_response_free_next_7_days_paris_1990.json",
        "tests/golden/horoscope_period_calculation_response_basic_next_7_days_paris_1990.json",
        "tests/golden/horoscope_period_calculation_response_premium_next_7_days_paris_1990.json",
    ] {
        let mut calculation = load_json(fixture);
        let date = calculation["period_resolution"]["included_dates"][3]
            .as_str()
            .unwrap()
            .to_owned();
        for snapshot in calculation["snapshots"].as_array_mut().unwrap() {
            if snapshot["date"] == date {
                snapshot["transits_to_natal"] = json!([]);
            }
        }
        let request = build_period_writer_request(&period_public_request(), &calculation).unwrap();
        let day = &request["semantic_brief"]["daily_signal_summary"][3];
        assert_eq!(day["date"], date);
        for field in ["evidence_keys", "theme_codes", "tone_codes"] {
            assert_eq!(day[field], json!([]));
        }
        assert!(day["intensity"].is_null());
        for field in ["keywords", "opportunity_keywords", "risk_keywords"] {
            assert_eq!(day[field], json!([]));
        }
        validate_period_writer_request_schema(&request).unwrap();
        let response = fake_period_writer_response(&request).unwrap();
        validate_period_response_contract(&request, &response).unwrap();
        if request["service_code"] == HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE {
            assert!(response["key_days"]
                .as_array()
                .unwrap()
                .iter()
                .all(|day| day["date"] != date));
        } else {
            assert_eq!(response["daily_timeline"][3]["evidence_keys"], json!([]));
            let mut wrong = response.clone();
            wrong["daily_timeline"][3]["evidence_keys"] =
                request["semantic_brief"]["daily_signal_summary"][0]["evidence_keys"].clone();
            assert!(validate_period_response_contract(&request, &wrong).is_err());
        }
        let mut wrong = request.clone();
        wrong["semantic_brief"]["daily_signal_summary"][0]["evidence_keys"] = json!([]);
        wrong["semantic_brief"]["daily_signal_summary"][0]["theme_codes"] = json!([]);
        wrong["semantic_brief"]["daily_signal_summary"][0]["tone_codes"] = json!([]);
        wrong["semantic_brief"]["daily_signal_summary"][0]["intensity"] = Value::Null;
        assert!(validate_period_writer_request_schema(&wrong).is_err());
        let mut wrong = request.clone();
        wrong["semantic_brief"]["daily_signal_summary"][3]["evidence_keys"] =
            request["semantic_brief"]["daily_signal_summary"][0]["evidence_keys"].clone();
        wrong["semantic_brief"]["daily_signal_summary"][3]["theme_codes"] =
            request["semantic_brief"]["daily_signal_summary"][0]["theme_codes"].clone();
        wrong["semantic_brief"]["daily_signal_summary"][3]["tone_codes"] =
            request["semantic_brief"]["daily_signal_summary"][0]["tone_codes"].clone();
        wrong["semantic_brief"]["daily_signal_summary"][3]["intensity"] = json!("low");
        assert!(validate_period_writer_request_schema(&wrong).is_err());
    }
}

#[test]
fn period_free_paris_1990_real_projection_without_june_17_signal() {
    let fixture =
        load_json("tests/fixtures/calculation/horoscope_period_no_signal_paris_1990.json");
    let public = validate_period_public_request(&fixture["public_request"]).unwrap();
    let request = build_period_writer_request(&public, &fixture["projection"]).unwrap();
    assert_eq!(
        request["service_code"],
        HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE
    );
    let day = &request["semantic_brief"]["daily_signal_summary"][3];
    assert_eq!(day["date"], "2026-06-17");
    assert_eq!(day["evidence_keys"], json!([]));
    assert_eq!(day["theme_codes"], json!([]));
    assert_eq!(day["tone_codes"], json!([]));
    assert!(day["intensity"].is_null());
    for field in ["keywords", "opportunity_keywords", "risk_keywords"] {
        assert_eq!(day[field], json!([]));
    }
    let response = fake_period_writer_response(&request).unwrap();
    validate_period_response_contract(&request, &response).unwrap();
    assert!(response["key_days"]
        .as_array()
        .unwrap()
        .iter()
        .all(|day| day["date"] != "2026-06-17"));
}
