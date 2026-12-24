use astral_calculator::astrology::uncertainty::WindowSummary;
use astral_calculator::features::simplified::application::simplified_natal_service::{
    CandidateSimplifiedCapability, SimplifiedNatalService,
};
use astral_calculator::infra::db::simplified_catalog_repository::SimplifiedCatalogRepository;
use serde_json::json;

#[tokio::test]
async fn candidate_signs_preserve_ambiguity_and_cusp_limits() {
    use astral_calculator::application::calculation_references::load_calculation_profile;
    use astral_calculator::application::chart_context::load_chart_context;
    use astral_calculator::infra::db::reference_repository::ReferenceRepository;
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
    let repo = ReferenceRepository::new(pool.clone());
    let version: i32 = sqlx::query_scalar(
        "SELECT id FROM astral_reference_versions WHERE version = 'calculation_2026_v1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let house = repo.house_system_id_by_code("placidus").await.unwrap();
    let context = load_chart_context(&repo, version, house).await.unwrap();
    let profile = load_calculation_profile(&repo, version, "traditional")
        .await
        .unwrap();
    let objects = &context.chart_objects;
    let sun = objects.iter().find(|o| o.code == "sun").unwrap();
    let moon = objects.iter().find(|o| o.code == "moon").unwrap();
    let first = &profile.signs[0];
    let second = &profile.signs[1];
    let point = |value: f64| json!({"at": 1, "value": value, "turns": 0});
    let measure = |value: f64| {
        let p = point(value);
        json!({"first":p, "last":p, "minimum":p, "maximum":p, "circular":false})
    };
    let summary: WindowSummary = serde_json::from_value(json!({
        "profile": [profile.profile.code, profile.version],
        "first_second": 1, "last_second": 2, "observed_seconds": 2,
        "states": {
            format!("position/{}", sun.id): [{"first":1,"last":2,"state":{"sign_id":first.id}}],
            format!("position/{}", moon.id): [
                {"first":1,"last":1,"state":{"sign_id":first.id}},
                {"first":2,"last":2,"state":{"sign_id":second.id}}
            ]
        },
        "measures": {
            format!("position/{}/sign_boundary_distance", sun.id): [measure(0.25)],
            format!("position/{}/sign_boundary_distance", moon.id): [measure(0.5)]
        }
    }))
    .unwrap();
    let service = SimplifiedNatalService::new(SimplifiedCatalogRepository::new(pool));
    let selection = service
        .present_candidate(
            None,
            Some(&summary),
            objects,
            Some(&profile),
            "natal_simplified",
        )
        .await
        .unwrap();
    assert_eq!(selection.sign_facts.len(), 1);
    assert_eq!(selection.sign_facts[0].object_code, "sun");
    assert_eq!(selection.sign_facts[0].sign_code, first.code);
    assert!(selection.sign_facts[0].longitude_deg.is_none());
    assert_eq!(selection.ambiguous_facts.len(), 1);
    assert_eq!(
        selection.ambiguous_facts[0].possible_sign_codes,
        vec![first.code.clone(), second.code.clone()]
    );
    assert!(selection
        .llm_payload
        .blocked_interpretation_fact_codes
        .contains(&"moon.sign".into()));
    assert!(!selection
        .llm_payload
        .allowed_fact_codes
        .contains(&"moon.sign".into()));
    assert!(!selection.limitations.is_empty());
    assert_eq!(selection.cusp_warnings.len(), 2);
}

#[test]
fn legacy_forbidden_topics_remain_readable_in_controls() {
    let controls: astral_calculator::features::simplified::LlmPayloadControls =
        serde_json::from_value(json!({
            "profile_code":"natal_simplified", "allowed_fact_codes":[],
            "allowed_astro_basis_fact_ids":[], "blocked_interpretation_fact_codes":[],
            "excluded_feature_codes":[], "profile_excluded_feature_codes":[],
            "allowed_limitation_mentions":[], "forbidden_topics":["houses"]
        }))
        .unwrap();
    assert_eq!(
        controls.forbidden_interpretation_topics,
        Some(vec!["houses".into()])
    );
}
