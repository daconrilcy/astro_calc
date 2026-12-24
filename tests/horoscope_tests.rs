use std::fs;
use std::path::{Path, PathBuf};

use astral_llm_api::api_contracts::load_published_schema;
use astral_llm_api::integration_routes::service_has_v1_orchestrator;
use astral_llm_application::horoscope::{
    build_period_writer_request, fake_period_writer_response, period_writer_messages,
    postprocess_period_provider_response, score_calculation, validate_period_public_request,
    validate_period_response_contract, validate_period_writer_request_schema,
    HOROSCOPE_BASIC_NEXT_7_DAYS_NATAL_SERVICE_CODE, HOROSCOPE_FREE_DAILY_SERVICE_CODE,
    HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE,
    HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE,
    HOROSCOPE_PREMIUM_NEXT_7_DAYS_NATAL_SERVICE_CODE, HOROSCOPE_SERVICE_CODE,
};
use astral_llm_domain::integration::IntegrationService;
use serde_json::{json, Value};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
        .canonicalize()
        .expect("repo root")
}

fn load_json(relative: &str) -> Value {
    let path = repo_root().join(relative);
    serde_json::from_str(&fs::read_to_string(path).expect("read fixture")).expect("json fixture")
}

fn period_public_request() -> astral_llm_application::horoscope::HoroscopePeriodPublicRequest {
    validate_period_public_request(&json!({
        "anchor_date": "2026-06-07",
        "timezone": "Europe/Paris",
        "chart_calculation_id": "chart_123",
        "target_language_code": "fr",
        "audience_level": "general",
        "astrologer_persona": {
            "persona_id": "narrative_fr",
            "tone": ["concret", "nuance"],
            "interpretation_style": "Mettre l'accent sur l'usage pratique."
        }
    }))
    .expect("valid public request")
}

fn period_writer_request(relative_fixture: &str) -> Value {
    let public = period_public_request();
    let calculation = load_json(relative_fixture);
    build_period_writer_request(&public, &calculation).expect("writer request")
}

#[test]
fn daily_scoring_accepts_current_supported_object_seed_contract() {
    let calculation =
        load_json("tests/golden/horoscope_calculation_response_free_daily_paris_1990.json");
    let scored = score_calculation(&calculation).expect("daily scoring");

    assert!(
        scored
            .iter()
            .any(|signal| signal.transiting_object == "moon"),
        "daily scoring must load active objects from horoscope_supported_objects.json"
    );
}

#[test]
fn horoscope_services_keep_active_orchestrators_after_contract_rename() {
    let codes = [
        HOROSCOPE_SERVICE_CODE,
        HOROSCOPE_FREE_DAILY_SERVICE_CODE,
        HOROSCOPE_PREMIUM_DAILY_LOCAL_2H_SLOTS_SERVICE_CODE,
        HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE,
        HOROSCOPE_BASIC_NEXT_7_DAYS_NATAL_SERVICE_CODE,
        HOROSCOPE_PREMIUM_NEXT_7_DAYS_NATAL_SERVICE_CODE,
    ];
    let catalog = load_json("json_db/llm_integration_services.json");
    let services: Vec<IntegrationService> =
        serde_json::from_value(catalog["data"].clone()).unwrap();
    for code in codes {
        let service = services
            .iter()
            .find(|service| service.service_code == code)
            .unwrap();
        assert!(service_has_v1_orchestrator(service), "{code}");
        assert_eq!(
            Some(service.payload_contract.as_str()),
            astral_contracts::horoscope_request_contract_version(code)
        );
        let mut wrong = service.clone();
        wrong.payload_contract = "horoscope_daily_natal_request".into();
        assert!(!service_has_v1_orchestrator(&wrong));
    }
}

#[test]
fn published_horoscope_contracts_are_current() {
    for contract in [
        "horoscope_daily_natal_request_v3",
        "horoscope_basic_daily_natal_request_v3",
        "horoscope_premium_daily_local_request_v3",
        "horoscope_interpretation_request",
        "horoscope_response",
        "horoscope_period_natal_request_v3",
        "horoscope_period_interpretation_request",
        "horoscope_period_writer_request",
        "horoscope_period_response",
        "horoscope_calculation_response_v2",
        "horoscope_period_calculation_response_v2",
    ] {
        assert!(
            load_published_schema(contract).is_some(),
            "missing published contract {contract}"
        );
    }
}

#[test]
fn period_writer_request_uses_unified_contract_for_all_subscription_levels() {
    let fixtures = [
        (
            HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE,
            "tests/golden/horoscope_period_calculation_response_free_next_7_days_paris_1990.json",
            "free_compact",
        ),
        (
            HOROSCOPE_BASIC_NEXT_7_DAYS_NATAL_SERVICE_CODE,
            "tests/golden/horoscope_period_calculation_response_basic_next_7_days_paris_1990.json",
            "basic_standard",
        ),
        (
            HOROSCOPE_PREMIUM_NEXT_7_DAYS_NATAL_SERVICE_CODE,
            "tests/golden/horoscope_period_calculation_response_premium_next_7_days_paris_1990.json",
            "premium_rich",
        ),
    ];

    for (service_code, fixture, detail_profile_code) in fixtures {
        let request = period_writer_request(fixture);
        assert_eq!(
            request["contract_version"],
            "horoscope_period_writer_request"
        );
        assert_eq!(request["service_code"], service_code);
        assert_eq!(request["detail_profile_code"], detail_profile_code);
        assert_eq!(
            request["output_contract_version"],
            "horoscope_period_response"
        );
        assert_eq!(request["target_language_code"], "fr");
        assert!(request["semantic_brief"].is_object());
        assert!(request["evidence"]
            .as_array()
            .is_some_and(|items| !items.is_empty()));
        validate_period_writer_request_schema(&request).expect("writer request schema");
    }
}

#[test]
fn period_writer_request_preserves_astrologer_persona_injection() {
    let request = period_writer_request(
        "tests/golden/horoscope_period_calculation_response_premium_next_7_days_paris_1990.json",
    );
    assert_eq!(request["astrologer_persona"]["persona_id"], "narrative_fr");
    assert_eq!(request["target_language_code"], "fr");
}

#[test]
fn fake_period_writer_response_matches_contract_for_each_period_profile() {
    let fixtures = [
        "tests/golden/horoscope_period_calculation_response_free_next_7_days_paris_1990.json",
        "tests/golden/horoscope_period_calculation_response_basic_next_7_days_paris_1990.json",
        "tests/golden/horoscope_period_calculation_response_premium_next_7_days_paris_1990.json",
    ];

    for fixture in fixtures {
        let request = period_writer_request(fixture);
        let response = fake_period_writer_response(&request).expect("fake response");
        validate_period_response_contract(&request, &response).expect("response contract");
    }
}

#[test]
fn period_postprocess_removes_provider_artifact_suffixes() {
    let request = period_writer_request(
        "tests/golden/horoscope_period_calculation_response_basic_next_7_days_paris_1990.json",
    );
    let mut response = fake_period_writer_response(&request).expect("fake period response");
    response["week_overview"]["trajectory"] = json!(
        "ouverture -> mise en mouvement -> pivot -> consolidation -> cloture (verification des limites)\"}'}]}</structured_reading> PMID:INVALID.json. The output seems malformed: I accidentally included extra braces and invalid parts. Need produce valid JSON per schema. Time's up."
    );

    let processed = postprocess_period_provider_response(&request, response);
    let trajectory = processed["week_overview"]["trajectory"]
        .as_str()
        .expect("trajectory text");

    assert!(trajectory.contains("passage à l'action"));
    assert!(!trajectory.contains("</structured_reading>"));
    assert!(!trajectory.contains("PMID:INVALID.json"));
    assert!(!trajectory.contains("The output seems malformed"));
    validate_period_response_contract(&request, &processed).expect("processed contract");
}

#[test]
fn period_postprocess_repairs_internal_phase_trajectory_artifacts() {
    let request = period_writer_request(
        "tests/golden/horoscope_period_calculation_response_basic_next_7_days_paris_1990.json",
    );
    let mut response = fake_period_writer_response(&request).expect("fake period response");
    response["week_overview"]["trajectory"] =
        json!("ouverture mise_en_mouvement pivot consolidation clôture (prudente) } } (removed)");

    let processed = postprocess_period_provider_response(&request, response);
    let trajectory = processed["week_overview"]["trajectory"]
        .as_str()
        .expect("trajectory text");

    assert!(!trajectory.contains("mise_en_mouvement"));
    assert!(!trajectory.contains('{'));
    assert!(!trajectory.contains('}'));
    assert!(!trajectory.to_lowercase().contains("(removed)"));
    assert!(trajectory.contains("passage à l'action"));
    validate_period_response_contract(&request, &processed).expect("processed contract");
}

#[test]
fn period_postprocess_runs_text_reprocessing_on_public_fields_only() {
    let request = period_writer_request(
        "tests/golden/horoscope_period_calculation_response_basic_next_7_days_paris_1990.json",
    );
    let mut response = fake_period_writer_response(&request).expect("fake period response");
    response["daily_timeline"][0]["text"] = json!("l impression demande d ajuster.");
    response["daily_timeline"][0]["evidence_keys"] =
        json!(["period:2026-06-14:2026-06-14:noon:moon:natal_house:10"]);

    let processed = postprocess_period_provider_response(&request, response);

    assert!(processed["daily_timeline"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .contains("l'impression"));
    assert_eq!(
        processed["daily_timeline"][0]["evidence_keys"],
        json!(["period:2026-06-14:2026-06-14:noon:moon:natal_house:10"])
    );
}

#[test]
fn period_postprocess_replaces_em_dash_in_public_text() {
    let request = period_writer_request(
        "tests/golden/horoscope_period_calculation_response_basic_next_7_days_paris_1990.json",
    );
    let mut response = fake_period_writer_response(&request).expect("fake period response");
    response["week_overview"]["text"] =
        json!("La semaine commence par un cadrage — puis avance vers une clarification.");

    let processed = postprocess_period_provider_response(&request, response);
    let text = processed["week_overview"]["text"]
        .as_str()
        .expect("week overview text");

    assert!(text.contains("cadrage - puis"));
    assert!(!text.contains('—'));
}

#[test]
fn period_system_prompts_forbid_meta_comments_about_output() {
    let basic_request = period_writer_request(
        "tests/golden/horoscope_period_calculation_response_basic_next_7_days_paris_1990.json",
    );
    let premium_request = period_writer_request(
        "tests/golden/horoscope_period_calculation_response_premium_next_7_days_paris_1990.json",
    );

    let basic_messages = period_writer_messages(&basic_request).expect("basic prompts");
    let premium_messages = period_writer_messages(&premium_request).expect("premium prompts");

    let basic_system = &basic_messages[0].content;
    let premium_system = &premium_messages[0].content;

    for prompt in [basic_system, premium_system] {
        assert!(
            prompt.contains("Never comment on the result")
                || prompt.contains("Ne commente jamais le résultat")
        );
        assert!(prompt.contains("JSON"));
        assert!(prompt.contains("schema") || prompt.contains("schéma"));
        assert!(prompt.contains("timeout"));
        assert!(prompt.contains("truncation") || prompt.contains("troncature"));
        assert!(prompt.contains("meta-commentary") || prompt.contains("méta-commentaire"));
        assert!(prompt.contains("trajectory must be one natural public sentence"));
        assert!(prompt.contains("never underscores"));
        assert!(prompt.contains("(removed)"));
    }
}

#[test]
fn period_writer_prompt_targets_renamed_public_contract() {
    let request = period_writer_request(
        "tests/golden/horoscope_period_calculation_response_premium_next_7_days_paris_1990.json",
    );
    let prompt = period_writer_messages(&request)
        .expect("writer messages")
        .into_iter()
        .map(|message| message.content)
        .collect::<Vec<_>>()
        .join("\n");

    assert!(prompt.contains("horoscope_period_response"));
    assert!(!prompt.contains("horoscope_period_response_v1"));
}

#[test]
fn renamed_period_response_golden_still_validates() {
    let request = period_writer_request(
        "tests/golden/horoscope_period_calculation_response_premium_next_7_days_paris_1990.json",
    );
    let response =
        load_json("tests/golden/horoscope_period_response_premium_next_7_days_fake.json");
    validate_period_response_contract(&request, &response).expect("golden response contract");
}
use astral_contracts::HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE;
use astral_llm_application::horoscope::{
    build_calculation_request_for_service, build_interpretation_request,
    build_period_calculation_request_for_service, validate_horoscope_calculation,
    validate_period_public_request_for_service, validate_public_request_for_service,
};

fn candidate_case(period: bool) -> (String, Value, Value) {
    let service = if period {
        HOROSCOPE_FREE_NEXT_7_DAYS_NATAL_SERVICE_CODE
    } else {
        HOROSCOPE_BASIC_DAILY_NATAL_SERVICE_CODE
    };
    let public = if period {
        json!({"request_contract_version":"horoscope_period_natal_request_v3",
            "astrology_profile":"traditional","reference_version_id":7,
            "anchor_date":"2026-06-07","timezone":"UTC","chart_calculation_id":"123"})
    } else {
        json!({"request_contract_version":"horoscope_basic_daily_natal_request_v3",
            "astrology_profile":"traditional","reference_version_id":7,
            "date":"2026-06-07","timezone":"UTC","target_language":"fr","chart_calculation_id":"123"})
    };
    let envelope = if period {
        let request = validate_period_public_request_for_service(service, &public).unwrap();
        build_period_calculation_request_for_service(service, &request).unwrap()
    } else {
        let request = validate_public_request_for_service(service, &public).unwrap();
        build_calculation_request_for_service(service, &request).unwrap()
    };
    let input = &envelope["request"];
    let items = if period {
        &input["scan_plan"]["snapshots"]
    } else {
        &input["slots"]
    };
    let mut days = json!({});
    let mut projections = Vec::new();
    let mut keys = Vec::new();
    for item in items.as_array().unwrap() {
        let (key, date, utc) = if period {
            (
                item["snapshot_key"].as_str().unwrap().to_string(),
                item["date"].as_str().unwrap().to_string(),
                item["reference_datetime_utc"].as_str().unwrap().to_string(),
            )
        } else {
            let date = input["period"]["date"].as_str().unwrap().to_string();
            let time = chrono::NaiveTime::parse_from_str(
                item["reference_local_time"].as_str().unwrap(),
                "%H:%M",
            )
            .or_else(|_| {
                chrono::NaiveTime::parse_from_str(
                    item["reference_local_time"].as_str().unwrap(),
                    "%H:%M:%S",
                )
            })
            .unwrap();
            let utc = chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d")
                .unwrap()
                .and_time(time)
                .and_utc()
                .to_rfc3339();
            (item["slot_code"].as_str().unwrap().to_string(), date, utc)
        };
        let positions = json!([
            {"position":{"chart_object_id":5,"object_code":"mars","sign_code":"aries"},"natal_house_number":1},
            {"position":{"chart_object_id":8,"object_code":"uranus","sign_code":"taurus"},"natal_house_number":2},
            {"position":{"chart_object_id":2,"object_code":"moon","sign_code":"cancer"},"natal_house_number":4}
        ]);
        let aspect = |source: i32, target: i32, id: i32, orb: f64, limit: f64| {
            json!({"source_id":source,"target_id":target,"aspect_id":id,"orb_deg":orb,
                "limit_deg":limit,"profile_id":1,"reference_version_id":7})
        };
        let aspects = json!([aspect(5, 8, 3, 8.5, 9.0), aspect(2, 5, 1, 0.3, 2.0)]);
        let sky = json!([{"source":"mars","target":"uranus","aspect":"square","orb_deg":8.5}]);
        let fact = json!({"key":key,"date":date,"instant_utc":utc,"positions":positions,
            "natal_targets":positions,"sky_aspects":[aspect(5, 8, 3, 8.5, 9.0)],
            "natal_transits":aspects,"local_chart":null,"local_house_placements":[],"angle_activations":[]});
        days[&date][&utc][&key] = fact;
        let transit = |source: i32,
                       target: i32,
                       id: i32,
                       object: &str,
                       natal: &str,
                       code: &str,
                       orb: f64,
                       house: i32| {
            json!({"evidence_key":format!("{utc}:{source}:{id}:{target}"),"fact_type":"transit_to_natal",
                "source":"profiled_transit","transiting_object":object,"natal_target":natal,
                "aspect":code,"orb_deg":orb,"natal_house":house})
        };
        let transits = json!([
            transit(5, 8, 3, "mars", "natal_uranus", "square", 8.5, 2),
            transit(2, 5, 1, "moon", "natal_mars", "conjunction", 0.3, 1)
        ]);
        keys.extend(
            transits
                .as_array()
                .unwrap()
                .iter()
                .map(|t| t["evidence_key"].clone()),
        );
        let mut slot = json!({"reference_datetime_utc":utc,
            "sky_snapshot":{"reference_datetime_utc":utc,"visible_objects":["mars","uranus","moon"],"source":"profiled_transit"},
            "moon_context":{"moon_sign":"cancer","natal_house":4,"source":"profiled_transit"},
            "transits_to_natal":transits,"current_sky_aspects":sky,
            "natal_house_activations":[{"object":"mars","house":1},{"object":"uranus","house":2},{"object":"moon","house":4}]});
        if period {
            slot["snapshot_key"] = json!(key);
            slot["date"] = json!(date);
        } else {
            slot["slot_code"] = json!(key);
            slot["reference_local_time"] = item["reference_local_time"].clone();
        }
        projections.push(slot);
    }
    let mut projection = json!({"service_code":service,"evidence_keys":keys});
    if period {
        projection["contract_version"] = json!("horoscope_period_calculation_response");
        projection["period_resolution"] = input["period_resolution"].clone();
        projection["scan_plan"] = input["scan_plan"].clone();
        projection["snapshots"] = json!(projections);
    } else {
        projection["contract_version"] = json!("horoscope_calculation_response");
        projection["period"] = input["period"].clone();
        projection["slots"] = json!(projections);
    }
    let version = if period {
        "horoscope_period_calculation_response_v2"
    } else {
        "horoscope_calculation_response_v2"
    };
    let response = json!({"contract_version":version,"projection":projection,
        "facts":{"astrology_profile":"traditional","reference_version_id":7,"profile_id":1,
            "aspect_codes":{"3":"square","1":"conjunction"},"days":days}});
    (service.to_string(), public, response)
}

fn reverse_arrays(value: &mut Value) {
    match value {
        Value::Array(items) => {
            items.reverse();
            for item in items {
                reverse_arrays(item);
            }
        }
        Value::Object(object) => {
            for item in object.values_mut() {
                reverse_arrays(item);
            }
        }
        _ => {}
    }
}

#[test]
fn candidate_facts_and_writer_selection_survive_permutations_and_reject_duplicates() {
    for period in [false, true] {
        let (service, public, response) = candidate_case(period);
        let projection =
            validate_horoscope_calculation(&service, &public, &response, period).unwrap();
        let mut permuted = response.clone();
        reverse_arrays(&mut permuted);
        let reordered =
            validate_horoscope_calculation(&service, &public, &permuted, period).unwrap();
        let writer = |projection: &Value| {
            if period {
                let request =
                    validate_period_public_request_for_service(&service, &public).unwrap();
                build_period_writer_request(&request, projection).unwrap()
            } else {
                let request = validate_public_request_for_service(&service, &public).unwrap();
                let signals = score_calculation(projection).unwrap();
                build_interpretation_request(&request, projection, &signals).unwrap()
            }
        };
        let selected = writer(&projection);
        assert_eq!(selected, writer(&reordered));
        let complete = projection["evidence_keys"].as_array().unwrap();
        let evidence = selected["evidence"].as_array().unwrap();
        assert!(evidence.len() < complete.len() || !period);
        for item in evidence {
            assert!(complete.contains(&item["evidence_key"]));
        }
        if period {
            assert!(evidence
                .iter()
                .any(|item| item["transiting_object"] == "mars"
                    && item["natal_target"] == "natal_uranus"
                    && item["aspect"] == "square"));
        }
        let mut wrong_profile = public.clone();
        wrong_profile["astrology_profile"] = json!("modern");
        assert!(
            validate_horoscope_calculation(&service, &wrong_profile, &response, period).is_err()
        );
        let mut duplicate = response;
        let field = if period { "snapshots" } else { "slots" };
        let transits = duplicate["projection"][field][0]["transits_to_natal"]
            .as_array_mut()
            .unwrap();
        transits.push(transits[0].clone());
        assert!(validate_horoscope_calculation(&service, &public, &duplicate, period).is_err());
    }
}

mod period_no_signal;
