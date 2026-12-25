use std::collections::BTreeSet;
use std::path::PathBuf;

use axum::http::StatusCode;
use serde_json::{json, Value};

#[path = "common/accuracy_categories.rs"]
mod accuracy_categories;
#[path = "common/accuracy_http.rs"]
mod accuracy_http;
#[path = "common/accuracy_numeric.rs"]
mod accuracy_numeric;
#[path = "calculation_facts_client.rs"]
mod calculation_facts_client;
#[path = "calculation_facts_oracle.rs"]
mod calculation_facts_oracle;

use accuracy_http::{assert_no_internal_data, HttpSetup};
use astral_calculator::application::calculation_references::load_calculation_profile;
use astral_calculator::infra::db::reference_repository::ReferenceRepository;

const SYSTEMS: [(&str, &str); 4] = [
    ("P", "placidus"),
    ("W", "whole_sign"),
    ("E", "equal"),
    ("O", "porphyry"),
];

fn vectors() -> Vec<Value> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/fixtures/calculation/accuracy_vectors.json");
    let file: Value = serde_json::from_slice(&std::fs::read(path).expect("V15 vectors")).unwrap();
    let cases = file["cases"].as_array().expect("cases").clone();
    let names: Vec<_> = cases.iter().map(|v| v["case"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L"]
    );
    let matrix: Value = serde_json::from_slice(
        &std::fs::read(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../tests/fixtures/calculation/natal_matrix.json"),
        )
        .unwrap(),
    )
    .unwrap();
    for (vector, original) in cases.iter().zip(matrix["cases"].as_array().unwrap()) {
        assert_eq!(vector["case"], original["case"]);
        assert_eq!(vector["date"], original["date"]);
        assert_eq!(vector["time"], original["time"]);
        assert_eq!(original["timezone"], "UTC");
        assert_eq!(vector["latitude"], original["location"]["latitude"]);
        assert_eq!(vector["longitude"], original["location"]["longitude"]);
    }
    for (vector, date) in
        cases[8..]
            .iter()
            .zip(["1980-01-01", "1992-02-29", "2017-01-01", "2026-06-21"])
    {
        assert_eq!(vector["date"], date);
        assert_eq!(vector["time"], "12:00:00");
        assert_eq!(vector["latitude"], 48.8566);
        assert_eq!(vector["longitude"], 2.3522);
    }
    cases
}

fn request(setup: &HttpSetup, vector: &Value, school: &str, system: &str, level: &str) -> Value {
    let mut body = setup.natal(school);
    let input = &mut body["request"]["input"];
    input["date"] = vector["date"].clone();
    input["precision"]["time"] = vector["time"].clone();
    input["precision"]["timezone"] = json!("UTC");
    input["location"]["latitude_deg"] = vector["latitude"].clone();
    input["location"]["longitude_deg"] = vector["longitude"].clone();
    input["systems"]["house_system"] = json!(system);
    body["projection_level"] = json!(level);
    body
}

fn export(name: &str, response: &Value) {
    if let Some(dir) = std::env::var_os("ASTRAL_ACCURACY_OUTPUT") {
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir).expect("create V15 output");
        let bytes = serde_json::to_vec_pretty(response).unwrap();
        std::fs::write(dir.join(format!("{name}.json")), bytes)
            .expect("write complete HTTP response");
    }
}

async fn calculate(setup: &HttpSetup, body: &Value, name: &str) -> Value {
    let (status, response) = setup.post(body).await;
    assert_eq!(status, StatusCode::OK, "{name}: {response}");
    setup
        .registry
        .validate("astro_engine_response_v2", &response)
        .unwrap_or_else(|e| panic!("{name} response schema: {e:?}"));
    setup
        .registry
        .validate("natal_facts_v1", &response["facts"])
        .unwrap_or_else(|e| panic!("{name} facts schema: {e:?}"));
    setup
        .registry
        .validate("llm_projection_natal_v1", &response["llm_payload"])
        .unwrap_or_else(|e| panic!("{name} projection schema: {e:?}"));
    for aspect in response["llm_payload"]["dynamics"]["major_aspects"]
        .as_array()
        .unwrap()
    {
        if aspect["quality"] == "Intensification" {
            assert_eq!(aspect["valence"], "Aucune tonalité", "{name}");
            assert!(aspect["intensity_modifier"].is_string(), "{name}");
        }
    }
    assert_no_internal_data(&response);
    export(name, &response);
    response
}

fn conjunction_witness(case: &str, system: &str, level: &str, response: &Value) {
    if !matches!(case, "B" | "C" | "E") {
        return;
    }
    if case == "B" {
        let aspects = response["llm_payload"]["dynamics"]["major_aspects"]
            .as_array()
            .unwrap();
        assert!(
            !aspects.iter().any(|a| a["aspect"]
                .as_str()
                .unwrap()
                .to_lowercase()
                .contains("conjonction")
                || a["quality"] == "Intensification"),
            "B/{system}/{level} must have no projected conjunction or intensification"
        );
        return;
    }
    let target = if case == "C" { "Moon" } else { "Saturn" };
    let facts = response["facts"]["aspects"].as_array().unwrap();
    let matches_pair = |a: &str, b: &str| {
        (a.eq_ignore_ascii_case("sun") && b.eq_ignore_ascii_case(target))
            || (b.eq_ignore_ascii_case("sun") && a.eq_ignore_ascii_case(target))
    };
    let fact_count = facts
        .iter()
        .filter(|a| {
            a["aspect_code"] == "conjunction"
                && matches_pair(
                    a["source_object_code"].as_str().unwrap(),
                    a["target_object_code"].as_str().unwrap(),
                )
        })
        .count();
    assert_eq!(fact_count, 1, "{case}/{system}/{level}: facts conjunction");
    let aspects = response["llm_payload"]["dynamics"]["major_aspects"]
        .as_array()
        .unwrap();
    let matching: Vec<_> = aspects
        .iter()
        .filter(|a| {
            let objects = a["objects"].as_array().unwrap();
            objects.len() == 2
                && matches_pair(objects[0].as_str().unwrap(), objects[1].as_str().unwrap())
        })
        .collect();
    let projected = case == "C" || (system != "equal" && matches!(level, "expert" | "rich"));
    assert_eq!(
        matching.len(),
        usize::from(projected),
        "{case}/{system}/{level}: projection count"
    );
    if !projected {
        return;
    }
    let aspect = matching[0];
    assert!(aspect["aspect"]
        .as_str()
        .unwrap()
        .to_lowercase()
        .contains("conjonction"));
    assert_eq!(aspect["quality"], "Intensification");
    assert_eq!(aspect["intensity_modifier"], "Amplifying");
    assert_eq!(aspect["valence"], "Aucune tonalité");
}

async fn expert_case(
    setup: &HttpSetup,
    vector: &Value,
    school: &str,
    system: &str,
    profile: &astral_calculator::domain::CalculationProfileSnapshot,
    measurements: &mut accuracy_numeric::Measurements,
    historical: &mut accuracy_numeric::Historical,
) -> Value {
    let case = vector["case"].as_str().unwrap();
    let body = request(setup, vector, school, system, "expert");
    let name = format!("{case}-{school}-{system}-expert");
    let first = calculate(setup, &body, &format!("{name}-first")).await;
    let reread = calculate(setup, &body, &format!("{name}-reread")).await;
    assert_eq!(first, reread, "{name}: complete reread differs");
    for response in [&first, &reread] {
        let facts = &response["facts"];
        assert_eq!(facts["provenance"]["astrology_profile"], school);
        calculation_facts_client::assert_resolvable(facts);
        calculation_facts_oracle::assert_aspects(facts, profile);
        accuracy_numeric::verify_selected_phases(facts, vector, profile.profile.phase_exact_deg);
        if matches!(case, "A" | "B" | "C" | "D" | "E" | "F" | "G" | "H") {
            accuracy_categories::verify(case, school, system, response);
            conjunction_witness(case, system, "expert", response);
        }
    }
    measurements.verify(vector, school, system, &first);
    if system == "placidus" && matches!(case, "A" | "B" | "C" | "D" | "E" | "F" | "G" | "H") {
        historical.verify(case, school, &first["facts"]);
    }
    first["facts"].clone()
}

#[tokio::test]
async fn v15_integrated_accuracy_matrix() {
    let cases = vectors();
    let setup = HttpSetup::new().await;
    let refs = ReferenceRepository::new(setup.pool.clone());
    let mut measurements = accuracy_numeric::Measurements::default();
    let mut historical = accuracy_numeric::Historical::new();
    let mut expert_count = 0;
    for school in ["traditional", "modern"] {
        let profile = load_calculation_profile(&refs, setup.version, school)
            .await
            .unwrap();
        for vector in &cases {
            let case = vector["case"].as_str().unwrap();
            let systems = if matches!(case, "I" | "J" | "K" | "L") {
                &SYSTEMS[..1]
            } else {
                &SYSTEMS[..]
            };
            for &(_, system) in systems {
                let expected_facts = expert_case(
                    &setup,
                    vector,
                    school,
                    system,
                    &profile,
                    &mut measurements,
                    &mut historical,
                )
                .await;
                expert_count += 1;
                if matches!(case, "C" | "E") {
                    for level in ["compact", "standard", "rich"] {
                        let body = request(&setup, vector, school, system, level);
                        let name = format!("{case}-{school}-{system}-{level}");
                        let first = calculate(&setup, &body, &format!("{name}-first")).await;
                        let reread = calculate(&setup, &body, &format!("{name}-reread")).await;
                        assert_eq!(first, reread, "{name}: complete reread differs");
                        for response in [&first, &reread] {
                            assert_eq!(
                                response["facts"], expected_facts,
                                "{name}: level changes facts"
                            );
                            conjunction_witness(case, system, level, response);
                        }
                    }
                }
            }
        }
    }
    assert_eq!(expert_count, 72);
    let names: BTreeSet<_> = cases.iter().map(|v| v["case"].as_str().unwrap()).collect();
    assert_eq!(names.len(), 12);
    measurements.finish();
    historical.finish();
}
