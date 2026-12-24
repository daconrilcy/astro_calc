mod calculation_facts_http;
mod calculation_facts_caps;
mod calculation_facts_caps_parity;
mod calculation_facts_http_natal;
mod calculation_facts_http_horoscope;
mod calculation_facts_http_window;
mod calculation_facts_client;
mod calculation_facts_oracle;
mod calculation_facts_setup;

use astral_calculator::application::calculation_references::load_calculation_profile;
use astral_calculator::application::ports::{CalculationTransactionManager, CandidateChartStore};
use astral_calculator::infra::db::{
    calculation_repository::CalculationRepository, reference_repository::ReferenceRepository,
};
use serde_json::Value;

use calculation_facts_setup::{projection, Setup};

#[tokio::test]
async fn complete_facts_survive_selection_storage_and_client_reconstruction() {
    let setup = Setup::new().await;
    let refs = ReferenceRepository::new(setup.pool.clone());
    let scope = format!("p8-{}", uuid::Uuid::new_v4());
    for school in ["traditional", "modern"] {
        let profile = load_calculation_profile(&refs, setup.version, school)
            .await
            .unwrap();
        let request = setup.request(school);
        let options = projection(&scope, "basic");
        let facts = setup
            .facade
            .calculate_natal_candidate_facts(request.clone(), options.clone())
            .await
            .unwrap();
        let value = serde_json::to_value(&facts).unwrap();
        eprintln!("{school}: {} aspects", facts.aspects.len());
        calculation_facts_client::assert_resolvable(&value);
        calculation_facts_oracle::assert_aspects(&value, &profile);
        assert_eq!(value["provenance"]["astrology_profile"], school);
        let id = setup
            .facade
            .calculate_natal_candidate(request.clone(), options.clone(), "compact", Some("Paris"))
            .await
            .unwrap();
        let compact = serde_json::to_value(&id.facts).unwrap();
        assert_eq!(value, compact);
        let expert = setup
            .facade
            .calculate_natal_candidate(request.clone(), options.clone(), "expert", None)
            .await
            .unwrap();
        assert_eq!(value, serde_json::to_value(&expert.facts).unwrap());
        assert_ne!(
            serde_json::to_value(&id.llm_payload).unwrap(),
            serde_json::to_value(&expert.llm_payload).unwrap()
        );
        let again = setup
            .facade
            .calculate_natal_candidate_facts(request, options)
            .await
            .unwrap();
        assert_eq!(value, serde_json::to_value(again).unwrap());
        let chart_id = id.audit_payload.payload.chart_calculation_id;
        let repo = CalculationRepository::new(setup.pool.clone());
        let mut tx = repo.begin().await.unwrap();
        let stored = repo
            .read_candidate_in_tx(&mut tx, chart_id)
            .await
            .unwrap()
            .unwrap();
        repo.commit(tx).await.unwrap();
        assert_eq!(
            value["positions"],
            serde_json::to_value(stored.facts.positions).unwrap()
        );
        assert_eq!(
            value["aspects"],
            serde_json::to_value(stored.facts.aspects).unwrap()
        );
        let cusps: Vec<_> = value["house_cusps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                let mut cusp = c.clone();
                cusp.as_object_mut().unwrap().remove("ruler_object_id");
                cusp.as_object_mut().unwrap().remove("ruler_weight");
                cusp
            })
            .collect();
        assert_eq!(
            Value::Array(cusps),
            serde_json::to_value(stored.facts.house_cusps).unwrap()
        );
        let text = serde_json::to_string(&value).unwrap();
        for secret in ["postgresql://", "DATABASE_URL", &scope] {
            assert!(!text.contains(secret));
        }
    }
}

#[tokio::test]
async fn client_scopes_do_not_share_chart_identity() {
    let setup = Setup::new().await;
    let request = setup.request("traditional");
    let a = format!("p8-a-{}", uuid::Uuid::new_v4());
    let b = format!("p8-b-{}", uuid::Uuid::new_v4());
    let first = setup
        .facade
        .calculate_natal_candidate(request.clone(), projection(&a, "basic"), "compact", None)
        .await
        .unwrap();
    let second = setup
        .facade
        .calculate_natal_candidate(request, projection(&b, "basic"), "compact", None)
        .await
        .unwrap();
    let first_id = first.audit_payload.payload.chart_calculation_id;
    assert_ne!(first_id, second.audit_payload.payload.chart_calculation_id);
    let horoscope = astral_calculator::features::horoscope::application::HoroscopeService::new(
        CalculationRepository::new(setup.pool.clone()),
        astral_calculator::infra::db::horoscope_repository::HoroscopeRepository::new(
            setup.pool.clone(),
        ),
        astral_calculator::infra::db::reference_repository::ReferenceRepository::new(
            setup.pool.clone(),
        ),
        std::sync::Arc::new(
            astral_calculator::astrology::ephemeris::SwissEphemerisEngine::new(&setup.ephe),
        ),
    );
    let selection = setup.request("traditional").selection;
    let runtime = astral_calculator::domain::RuntimeOptions::default();
    assert!(horoscope
        .load_validated_candidate(first_id, &selection, &runtime, &a)
        .await
        .is_ok());
    assert!(horoscope
        .load_validated_candidate(first_id, &selection, &runtime, &b)
        .await
        .is_err());
    assert_eq!(
        serde_json::to_value(first.facts).unwrap(),
        serde_json::to_value(second.facts).unwrap()
    );
}

#[tokio::test]
async fn missing_editorial_labels_do_not_hide_facts() {
    let setup = Setup::new().await;
    let schema = format!("p8_labels_{}", uuid::Uuid::new_v4().simple());
    sqlx::query(&format!("CREATE SCHEMA {schema}"))
        .execute(&setup.pool)
        .await
        .unwrap();
    let create = format!("CREATE TABLE {schema}.astral_projection_label_definitions AS SELECT * FROM public.astral_projection_label_definitions WHERE false");
    let created = sqlx::query(&create).execute(&setup.pool).await;
    if let Err(error) = created {
        sqlx::query(&format!("DROP SCHEMA {schema} CASCADE"))
            .execute(&setup.pool)
            .await
            .unwrap();
        panic!("shadow catalog: {error}");
    }
    let search_path = format!("SET search_path TO {schema}, public");
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(4)
        .after_connect(move |connection, _| {
            let query = search_path.clone();
            Box::pin(async move {
                sqlx::query(&query).execute(connection).await?;
                Ok(())
            })
        })
        .connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let shadow = pool.clone();
    let request = setup.request("traditional");
    let ephe = setup.ephe.clone();
    let result = tokio::spawn(async move {
        let facade = astral_calculator::runtime::build_runtime_service(
            shadow,
            astral_calculator::astrology::ephemeris::SwissEphemerisEngine::new(ephe),
            astral_calculator::domain::RuntimeOptions::default(),
        );

        let options = projection(&format!("p8-labels-{}", uuid::Uuid::new_v4()), "basic");
        let facts = facade
            .calculate_natal_candidate_facts(request.clone(), options.clone())
            .await;
        let projected = facade
            .calculate_natal_candidate(request, options, "compact", None)
            .await;
        (facts.is_ok(), projected.is_err())
    })
    .await;
    pool.close().await;
    sqlx::query(&format!("DROP SCHEMA {schema} CASCADE"))
        .execute(&setup.pool)
        .await
        .unwrap();

    assert_eq!(result.unwrap(), (true, true));
}

#[tokio::test]
async fn simplified_exact_scope_and_precision_limits_are_explicit() {
    let setup = Setup::new().await;
    let scope = format!("p8-simplified-{}", uuid::Uuid::new_v4());
    let options = projection(&scope, "basic");
    let mut request = setup.request("modern");
    request.selection.interpretation_profile_code = Some("natal_simplified".into());
    let angular = setup
        .facade
        .calculate_simplified_candidate(request.clone(), options.clone())
        .await
        .unwrap();
    let angular_json = serde_json::to_value(angular).unwrap();
    assert_eq!(angular_json["facts"]["scope"], "angular");
    calculation_facts_client::assert_resolvable(&angular_json["facts"]["data"]);

    let mut sky_request = request.clone();
    sky_request.input.location = None;
    let sky = setup
        .facade
        .calculate_simplified_candidate(sky_request.clone(), options.clone())
        .await
        .unwrap();
    let sky_json = serde_json::to_value(sky).unwrap();
    assert_eq!(sky_json["facts"]["scope"], "sky");
    assert_eq!(sky_json["facts"]["data"]["observed_seconds"], 1);
    assert!(sky_json["sign_facts"].as_array().unwrap().iter().all(|f| ![
        "ascendant",
        "descendant",
        "mc",
        "ic"
    ]
    .contains(&f["object_code"].as_str().unwrap())));

    sky_request.input.precision = serde_json::from_value(serde_json::json!({
        "precision": "approximate", "time": "12:00:00", "timezone": "UTC",
        "interval": {"start": "2000-01-01T12:00:00", "end": "2000-01-01T12:00:03"}
    }))
    .unwrap();
    assert!(setup
        .facade
        .calculate_simplified_candidate(sky_request, options)
        .await
        .is_err());
}
