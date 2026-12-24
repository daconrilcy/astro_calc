use serde_json::Value;
use std::path::Path;

use super::calculation_facts_http::{assert_ok, HttpSetup, FACTS, NATAL};

fn export(school: &str, kind: &str, value: &Value) {
    if std::env::var("ASTRAL_V04_EXPORT").as_deref() != Ok("1") {
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let path = root
        .join("tmp_target")
        .join(format!("p8-api-{school}-{kind}.json"));
    std::fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

#[tokio::test]
async fn p8_v04_export() {
    let setup = HttpSetup::new().await;
    for school in ["traditional", "modern"] {
        let mut request = setup.natal(school, false);
        request["projection_level"] = "expert".into();
        let (status, engine) = setup.post(NATAL, &request).await;
        assert_ok(status, &engine);
        let (status, facts) = setup.post(FACTS, &request).await;
        assert_ok(status, &facts);
        assert_eq!(engine["facts"], facts);
        export(school, "engine", &engine);
        export(school, "facts", &facts);
    }
}
