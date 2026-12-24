use std::fs;
use std::path::{Path, PathBuf};

use astral_gateway::NatalReadingRequestV3;
use jsonschema::{Draft, JSONSchema};
use serde_json::{json, Value};

#[test]
fn gateway_schemas_validate_natal_requests_and_reject_legacy_or_secret_fields() {
    let schema = compile_schema("public/natal_reading_request_v3.schema.json");
    for profile in ["traditional", "modern"] {
        for precision in [
            json!({"precision":"exact", "time":"12:30:00", "timezone":"Europe/Paris"}),
            json!({"precision":"approximate", "time":"12:30:00"}),
            json!({"precision":"unknown"}),
        ] {
            let request = json!({
                "request_contract_version":"natal_reading_request_v3",
                "context":{"target_language_code":"fr", "audience_level":"beginner"},
                "astrology_profile":profile, "reference_version_id":1,
                "birth":{"date":"2000-01-01", "precision":precision,
                    "systems":{"zodiacal_reference_system":"tropical",
                    "coordinate_reference_system":"geocentric", "house_system":"placidus"}}
            });
            assert!(schema.is_valid(&request));
            let typed: NatalReadingRequestV3 = serde_json::from_value(request.clone()).unwrap();
            assert!(schema.is_valid(&serde_json::to_value(typed).unwrap()));
            let mut secret = request.clone();
            secret["context"]["idempotency_key"] = json!("secret");
            assert!(!schema.is_valid(&secret));
            assert!(serde_json::from_value::<NatalReadingRequestV3>(secret).is_err());
            let mut missing = request;
            missing.as_object_mut().unwrap().remove("astrology_profile");
            assert!(!schema.is_valid(&missing));
        }
    }
}

#[test]
fn natal_response_envelope_requires_exactly_the_status_payload() {
    let mut envelope = read_schema("public/natal_reading_response_v3.schema.json");
    // Test the envelope independently of the calculator's large factual payload.
    envelope["properties"]["calculation"] = json!({"type":"object"});
    let schema = compile_value(&envelope);
    let base = json!({
        "metadata":{"product_code":"natal_full_free","tier":"free","variant":"full",
            "contract_version":"natal_reading_response_v3"},
        "quality":{}, "calculation":{}
    });
    for (status, field) in [("available", "reading"), ("inspection", "llm_request")] {
        let mut response = base.clone();
        response["reading_status"] = json!(status);
        response[field] = json!({});
        assert!(schema.is_valid(&response));
        response[if field == "reading" {
            "llm_request"
        } else {
            "reading"
        }] = json!({});
        assert!(!schema.is_valid(&response));
    }
    let mut unavailable = base;
    unavailable["reading_status"] = json!("unavailable");
    assert!(schema.is_valid(&unavailable));
    unavailable["reading"] = json!({});
    assert!(!schema.is_valid(&unavailable));
    assert!(!compile_schema("public/natal_reading_response_v3.schema.json").is_valid(&unavailable));
}

#[test]
fn natal_progress_allows_only_public_resume_paths_and_no_secret_values() {
    let schema = compile_schema("public/natal_calculation_progress_v1.schema.json");
    let progress = json!({
        "contract_version":"natal_calculation_progress_v1", "status":"progress",
        "cursor":0, "total":10, "resume":true,
        "resume_instruction":{"method":"POST", "path":"/v2/natal/full/free/inspect",
            "body":"unchanged", "headers":["idempotency-key","x-window-resume-secret","x-window-resume"],
            "resume_header_value":"true"}
    });
    for variant in ["full", "simplified"] {
        for tier in ["free", "basic", "premium"] {
            for suffix in ["", "/inspect"] {
                let mut candidate = progress.clone();
                candidate["resume_instruction"]["path"] =
                    json!(format!("/v2/natal/{variant}/{tier}{suffix}"));
                assert!(schema.is_valid(&candidate));
            }
        }
    }
    let mut invalid = progress;
    invalid["resume_instruction"]["secret"] = json!("secret");
    assert!(!schema.is_valid(&invalid));
    invalid
        .as_object_mut()
        .unwrap()
        .remove("resume_instruction");
    assert!(!schema.is_valid(&invalid));
}

fn compile_schema(path: &str) -> JSONSchema {
    compile_value(&read_schema(path))
}

fn compile_value(schema: &Value) -> JSONSchema {
    let mut options = JSONSchema::options();
    options.with_draft(Draft::Draft202012);
    for directory in ["common", "calculator", "public"] {
        for entry in fs::read_dir(repo_root().join("contracts").join(directory)).unwrap() {
            let path = entry.unwrap().path();
            if !path.is_file() || path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let value: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
            if let Some(id) = value.get("$id").and_then(Value::as_str) {
                options.with_document(id.to_owned(), value.clone());
            }
        }
    }
    options.compile(schema).expect("compile local schema")
}

fn read_schema(path: &str) -> Value {
    serde_json::from_slice(&fs::read(repo_root().join("contracts").join(path)).unwrap()).unwrap()
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}
