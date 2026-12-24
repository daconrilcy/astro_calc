use super::build_test_state;
use axum::{body::Body, http::Request};
use serde_json::{json, Value};
use tower::ServiceExt;

fn assert_projection_witnesses(
    case: &Value,
    system: &Value,
    level: &str,
    language: &str,
    body: &Value,
) {
    if system != "placidus" || level != "expert" {
        return;
    }
    let aspects = body["llm_payload"]["dynamics"]["major_aspects"]
        .as_array()
        .expect("aspects");
    let find_pair = |target: &str| {
        aspects
            .iter()
            .find(|aspect| aspect["objects"] == json!(["Sun", target]))
            .unwrap_or_else(|| panic!("missing Sun/{target} witness for {case}"))
    };
    match case.as_str().expect("case code") {
        "C" | "E" => {
            let target = if case == "C" { "Moon" } else { "Saturn" };
            let conjunction = find_pair(target);
            assert_eq!(conjunction["quality"], "Intensification");
            assert_eq!(conjunction["intensity_modifier"], "Amplifying");
            let expected = match language {
                "fr" => "Aucune tonalité",
                "en" => "No tonal valence",
                "es" => "Sin tonalidad",
                "de" => "Keine Tonalität",
                _ => unreachable!(),
            };
            assert_eq!(conjunction["valence"], expected);
        }
        "B" => {
            let trine = find_pair("Saturn");
            assert_eq!(trine["quality"], "Flow");
            assert_eq!(trine["valence"], "Harmonious");
            assert!(trine.get("intensity_modifier").is_none());
            let signals = body["audit_payload"]["payload"]["signals"]
                .as_array()
                .expect("signals");
            assert!(
                !signals
                    .iter()
                    .any(|signal| signal["evidence"]["aspect_code"] == "conjunction"
                        && signal["aspect_context"].is_object()),
                "B must be a witness without conjunction"
            );
        }
        _ => {}
    }
}

async fn rejects_unknown_projection_roles(
    state: &astral_calculator_http::state::AppState,
    body: &Value,
) {
    use astral_calculator::engine::projection::{
        build_llm_projection_natal_v1, is_active_major_aspect_signal, LlmProjectionBuildContext,
    };
    use astral_calculator::infra::db::{
        catalog_repository::CatalogRepository, projection_repository::ProjectionRepository,
        reference_repository::ReferenceRepository,
    };
    let refs = ReferenceRepository::new(state.pool.clone());
    let catalogs = CatalogRepository::new(state.pool.clone());
    let projections = ProjectionRepository::new(state.pool.clone());
    let version = refs
        .default_reference_version_id()
        .await
        .expect("reference version");
    let catalog = catalogs
        .basic_payload_catalog("basic", "natal_structured_v14", version)
        .await
        .expect("catalog");
    let profile = projections
        .llm_projection_profile("llm_projection_natal_v1", "expert")
        .await
        .expect("projection profile");
    let houses = refs.house_references().await.expect("houses");
    let axes = refs.house_axis_references().await.expect("axes");
    let angles = refs.angle_point_references().await.expect("angles");
    let motions = refs.motion_state_references().await.expect("motions");
    let conditions = refs
        .accidental_dignity_condition_references()
        .await
        .expect("conditions");
    let context = LlmProjectionBuildContext {
        birth_location_label: "",
        language_code: "fr",
        zodiac_label: "",
        coordinate_label: "",
        house_system_label: "",
        house_axes: &axes,
        projection_reason_definitions: &catalog.projection_reason_definitions,
        projection_label_definitions: &catalog.projection_label_definitions,
        house_references: &houses,
        angle_points: &angles,
        motion_states: &motions,
        accidental_condition_definitions: &conditions,
        essential_dignity_rules: &catalog.essential_dignity_rules,
    };
    let mut payload: astral_calculator::domain::BasicPayload =
        serde_json::from_value(body["audit_payload"]["payload"].clone()).expect("payload");
    let signal = payload
        .signals
        .iter_mut()
        .find(|signal| {
            is_active_major_aspect_signal(signal)
                && signal
                    .aspect_context
                    .as_ref()
                    .and_then(|ctx| ctx["primary_valence"].as_str())
                    .is_some()
        })
        .expect("tonal major aspect");
    signal.aspect_context.as_mut().expect("context")["primary_valence"] =
        json!("unknown_role_code");
    let error = build_llm_projection_natal_v1(&payload, &profile, &context).unwrap_err();
    assert!(error.to_string().contains("unknown_role_code"), "{error}");
}

#[tokio::test]
async fn historical_matrix_projects_and_reuses_all_facts() {
    let mut state = build_test_state().await;
    state.config.api_key = None;
    let status =
        astral_calculator_http::reference_status::check_reference_status(&state.pool).await;
    assert_eq!(status.status, "ready", "{status:?}");
    let schemas = &state.schema_registry;
    let app = astral_calculator_http::build_app(state.clone());
    let matrix: Value =
        serde_json::from_str(include_str!("fixtures/calculation/natal_matrix.json"))
            .expect("historical matrix");
    let mut absence_count = 0;
    let mut requests = Vec::new();
    for case in matrix["cases"].as_array().expect("cases") {
        for system in matrix["house_systems"].as_array().expect("systems") {
            requests.push((case.clone(), system.clone(), "expert", "fr"));
            if matches!(case["case"].as_str(), Some("C" | "E")) {
                for level in ["compact", "standard", "rich"] {
                    requests.push((case.clone(), system.clone(), level, "fr"));
                }
            }
        }
    }
    let case = matrix["cases"][2].clone();
    for language in ["en", "es", "de"] {
        requests.push((case.clone(), json!("placidus"), "expert", language));
    }
    for (case, system, level, language) in requests {
        let mut birth = case.clone();
        birth.as_object_mut().expect("case object").remove("case");
        birth["time_precision"] = json!("exact");
        let request = json!({
            "request_contract_version": matrix["request_contract_version"],
            "calculation": {"type": "natal", "house_system": system},
            "birth": birth,
            "projection": {"level": level, "language_code": language}
        });
        let mut previous: Option<Value> = None;
        for _ in 0..2 {
            let response = app
                .clone()
                .oneshot(
                    Request::post("/v1/internal/calculations/natal")
                        .header("content-type", "application/json")
                        .body(Body::from(request.to_string()))
                        .expect("request"),
                )
                .await
                .expect("response");
            let status = response.status();
            let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .expect("body");
            let body: Value = serde_json::from_slice(&bytes).expect("JSON response");
            assert_eq!(status, 200, "{case} {system} {level} {language}: {body}");
            schemas
                .validate("astro_engine_response_v1", &body)
                .expect("response schema");
            schemas
                .validate("llm_projection_natal_v1", &body["llm_payload"])
                .expect("projection schema");
            assert_projection_witnesses(&case["case"], &system, level, language, &body);
            if case["case"] == "B"
                && system == "placidus"
                && level == "expert"
                && language == "fr"
                && previous.is_none()
            {
                rejects_unknown_projection_roles(&state, &body).await;
            }
            let aspects = body["llm_payload"]["dynamics"]["major_aspects"]
                .as_array()
                .expect("aspects");
            for aspect in aspects {
                let expected = match language {
                    "fr" => "Aucune tonalité",
                    "en" => "No tonal valence",
                    "es" => "Sin tonalidad",
                    "de" => "Keine Tonalität",
                    _ => unreachable!(),
                };
                if aspect["quality"] == "Intensification" {
                    assert_eq!(aspect["valence"], expected);
                    assert!(aspect["intensity_modifier"].is_string());
                }
                if let Some(modifier) = aspect["intensity_modifier"].as_str() {
                    assert!(
                        matches!(modifier, "Amplifying" | "Obsessive focus"),
                        "{modifier}"
                    );
                    assert_ne!(aspect["valence"], "Amplifying");
                }
                if aspect["valence"] == expected {
                    absence_count += 1;
                }
            }
            let mut current: Vec<String> = aspects
                .iter()
                .map(|aspect| {
                    json!([
                        aspect["aspect"],
                        aspect["objects"],
                        aspect["valence"],
                        aspect["intensity_modifier"]
                    ])
                    .to_string()
                })
                .collect();
            current.sort();
            let current = json!(current);
            if let Some(first) = previous.take() {
                assert!(
                    first == current,
                    "aspect roles changed on reuse for {case} {system}"
                );
            } else {
                previous = Some(current);
            }
        }
    }
    assert!(absence_count > 0, "matrix must exercise tonal absence");
}

#[tokio::test]
async fn health_ready_returns_503_when_reference_missing() {
    let url = std::env::var("DATABASE_URL").expect("explicit test DATABASE_URL");
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect(&url)
        .await
        .expect("test database");
    let database: String = sqlx::query_scalar("SELECT current_database()")
        .fetch_one(&pool)
        .await
        .expect("database identity");
    assert_eq!(
        Some(database.as_str()),
        url.split('/').next_back().and_then(|v| v.split('?').next())
    );
    let mut state = build_test_state().await;
    state.config.api_key = None;
    state.pool = pool.clone();
    let app = astral_calculator_http::build_app(state);
    async fn health(app: &axum::Router) -> axum::http::StatusCode {
        app.clone()
            .oneshot(Request::get("/health/ready").body(Body::empty()).unwrap())
            .await
            .unwrap()
            .status()
    }
    assert_eq!(health(&app).await, 200);
    sqlx::query("CREATE TEMP TABLE astral_projection_label_definitions AS SELECT * FROM public.astral_projection_label_definitions")
        .execute(&pool).await.expect("isolated temporary catalog");
    sqlx::query("DELETE FROM pg_temp.astral_projection_label_definitions WHERE label_family = 'tonal_absence' AND label_code = 'fr'")
        .execute(&pool).await.expect("remove required label");
    assert_eq!(health(&app).await, 503);
    sqlx::query("INSERT INTO pg_temp.astral_projection_label_definitions SELECT * FROM public.astral_projection_label_definitions WHERE label_family = 'tonal_absence' AND label_code = 'fr'")
        .execute(&pool).await.expect("restore required label");
    assert_eq!(health(&app).await, 200);
    sqlx::query("UPDATE pg_temp.astral_projection_label_definitions SET label_template_en = '' WHERE label_family = 'tonal_absence' AND label_code = 'fr'")
        .execute(&pool).await.expect("empty required label");
    assert_eq!(health(&app).await, 503);
    pool.close().await;
}
