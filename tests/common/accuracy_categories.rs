use serde_json::Value;

#[path = "accuracy_categories/celestial.rs"]
mod celestial;
#[path = "accuracy_categories/houses.rs"]
mod houses;
#[path = "accuracy_categories/rulership.rs"]
mod rulership;

fn list(value: &Value) -> &[Value] {
    value.as_array().expect("expected array")
}

fn number(value: &Value) -> i64 {
    value.as_i64().expect("expected integer")
}

fn text(value: &Value) -> &str {
    value.as_str().expect("expected string")
}

fn lookup<'a>(dictionary: &'a Value, collection: &str, id: &Value) -> &'a Value {
    dictionary[collection]
        .get(number(id).to_string())
        .expect("missing dictionary entry")
}

/// Verify categorical facts and their representation in the audit and projection.
pub fn verify(case: &str, school: &str, system: &str, response: &Value) {
    let facts = &response["facts"];
    assert_eq!(facts["provenance"]["astrology_profile"], school);
    let audit = &response["audit_payload"]["payload"];
    let projection = &response["llm_payload"];
    houses::verify(case, school, system, facts, audit, projection);
    celestial::verify(school, facts, audit);
    rulership::verify(school, facts, audit);
}
