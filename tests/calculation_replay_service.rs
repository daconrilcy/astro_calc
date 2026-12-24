use std::path::PathBuf;
use std::sync::Arc;

use astral_calculator::astrology::ephemeris::SwissEphemerisEngine;
use astral_calculator::domain::{
    AstrologyProfile, CandidateBirth, CandidateLocation, CandidateRequest, CandidateSelection,
    CandidateSystems, CivilPrecision, RuntimeOptions,
};
use astral_calculator::features::natal::application::natal_calculation_service::{
    CandidateNatalResult, CandidateProjectionOptions,
};
use astral_calculator::features::natal::application::NatalCalculationService;
use astral_calculator::infra::db::{
    calculation_repository::CalculationRepository, catalog_repository::CatalogRepository,
    reference_repository::ReferenceRepository,
};
use sqlx::PgPool;

use super::calculation_geometry_support::Case;

pub(super) type Service = NatalCalculationService<
    CalculationRepository,
    CatalogRepository,
    ReferenceRepository,
    SwissEphemerisEngine,
>;

pub(super) fn service(pool: &PgPool, path: PathBuf, options: RuntimeOptions) -> Service {
    NatalCalculationService::new(
        CalculationRepository::new(pool.clone()),
        CatalogRepository::new(pool.clone()),
        ReferenceRepository::new(pool.clone()),
        Arc::new(SwissEphemerisEngine::new(path)),
        options,
    )
}

pub(super) fn ephemeris_path() -> PathBuf {
    std::env::var_os("ASTRAL_EPHEMERIS_PATH")
        .expect("isolated ephemeris path required")
        .into()
}

pub(super) fn unique_label() -> String {
    format!(
        "p5-recette-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )
}

pub(super) fn request(
    case: &Case,
    version: i32,
    profile: AstrologyProfile,
    label: &str,
) -> CandidateRequest<CandidateBirth> {
    let instant = case.instant();
    CandidateRequest {
        subject_label: Some(label.into()),
        selection: CandidateSelection {
            astrology_profile: profile,
            reference_version_id: version,
            interpretation_profile_code: None,
            predictive_profile_code: None,
        },
        input: CandidateBirth {
            date: instant.date_naive(),
            precision: CivilPrecision::Exact {
                time: instant.time(),
                timezone: "UTC".into(),
                utc_offset_seconds: Some(0),
            },
            location: Some(CandidateLocation {
                latitude_deg: case.location.latitude,
                longitude_deg: case.location.longitude,
            }),
            systems: CandidateSystems {
                zodiacal_reference_system: "tropical".into(),
                coordinate_reference_system: "geocentric".into(),
                house_system: "placidus".into(),
            },
        },
    }
}

pub(super) fn projection(language: &str, key: &str) -> CandidateProjectionOptions {
    CandidateProjectionOptions {
        product_code: "basic".into(),
        language_code: language.into(),
        client_idempotency_key: Some(key.into()),
        client_scope: "p5-recette-client".into(),
    }
}

pub(super) async fn count(pool: &PgPool, label: &str) -> (i64, i64, i64) {
    sqlx::query_as(
        "SELECT count(DISTINCT c.id), count(DISTINCT p.id),
                count(DISTINCT (p.product_code, p.language_id)) FILTER (WHERE p.id IS NOT NULL)
         FROM astral_chart_calculations c
         LEFT JOIN astral_interpretation_generation_payloads p ON p.chart_calculation_id = c.id
         WHERE c.subject_label = $1 AND c.status = 'completed'",
    )
    .bind(label)
    .fetch_one(pool)
    .await
    .unwrap()
}

pub(super) async fn clean(pool: &PgPool, label: &str) {
    let mut tx = pool.begin().await.unwrap();
    for table in [
        "astral_calculated_aspects",
        "astral_calculated_chart_object_positions",
        "astral_calculated_house_cusps",
        "astral_interpretation_generation_payloads",
        "astral_interpretation_signals",
    ] {
        let query = format!(
            "DELETE FROM {table} WHERE chart_calculation_id IN
             (SELECT id FROM astral_chart_calculations WHERE subject_label = $1)"
        );
        sqlx::query(&query)
            .bind(label)
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    sqlx::query("DELETE FROM astral_chart_calculations WHERE subject_label = $1")
        .bind(label)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

pub(super) async fn guarded<F>(pool: PgPool, label: String, future: F)
where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    let outcome = tokio::spawn(future).await;
    clean(&pool, &label).await;
    outcome.unwrap();
}

fn compare_results(first: &CandidateNatalResult, replay: &CandidateNatalResult) {
    assert_eq!(first.chart_calculation_id, replay.chart_calculation_id);
    assert_eq!(first.facts, replay.facts);
    assert_eq!(first.facts.positions.len(), 14);
    assert_eq!(first.facts.house_cusps.len(), 12);
    assert!(!first.facts.aspects.is_empty());
    assert_eq!(
        serde_json::to_value(&first.payload).unwrap(),
        serde_json::to_value(&replay.payload).unwrap()
    );
    let evidence = |result: &CandidateNatalResult| {
        serde_json::json!({
            "profile": result.evidence.profile_code,
            "version": result.evidence.reference_version,
            "convention": result.evidence.convention,
            "houses": result.evidence.house_scores,
            "chains": result.evidence.rulership_chains,
            "essential": result.evidence.essential_dignities,
            "accidental": result.evidence.accidental_dignities,
            "lunar": result.evidence.lunar_phase,
        })
    };
    assert_eq!(evidence(first), evidence(replay));
    assert_eq!(
        serde_json::to_value(&first.identity.provenance).unwrap(),
        serde_json::to_value(&replay.identity.provenance).unwrap()
    );
    assert_eq!(
        first.identity.calculation_profile_version_id,
        replay.identity.calculation_profile_version_id
    );
    assert_eq!(
        first.identity.projection_reference_version_id,
        replay.identity.projection_reference_version_id
    );
}

#[tokio::test]
async fn concurrent_candidates_and_rebuilt_editorial_variant() {
    let (setup, repo) = super::setup().await;
    let pool = repo.pool().clone();
    let label = unique_label();
    let test_pool = pool.clone();
    let test_label = label.clone();
    guarded(pool, label, async move {
        let service = service(&test_pool, ephemeris_path(), RuntimeOptions::default());
        let case = &super::matrix()[1];
        let mut req = request(case, setup.context.reference_version_id, AstrologyProfile::Traditional, &test_label);
        req.input.systems.house_system = "equal".into();
        let opts = projection("fr", &test_label);
        let (a, b) = tokio::join!(
            service.calculate_candidate(req.clone(), opts.clone()),
            service.calculate_candidate(req.clone(), opts.clone()),
        );
        let (a, b) = (a.unwrap(), b.unwrap());
        compare_results(&a, &b);
        assert_eq!(count(&test_pool, &test_label).await, (1, 1, 1));
        let mc = a.facts.positions.iter().find(|p| p.object_code == "mc").unwrap();
        assert_eq!(mc.house_number, Some(9));
        assert_eq!(mc.angle_context().unwrap().associated_house_number, Some(10));
        let rulers = &a.payload.rulership_context.dominant_house_rulers;
        assert!(!rulers.is_empty());
        for ruler in rulers {
            let house: i32 = ruler.source_code.strip_prefix("house_").unwrap().parse().unwrap();
            let cusp = a.facts.house_cusps.iter().find(|c| c.house_number == house).unwrap();
            let sign = &setup.context.references.signs[(cusp.longitude_deg / 30.0) as usize];
            assert_eq!(ruler.sign_code, sign.code);
            let domicile = setup.profiles[0].domiciles.iter().find(|d|
                d.sign_id == sign.id).unwrap();
            let object = setup.context.chart_objects.iter().find(|o|
                o.id == domicile.chart_object_id).unwrap();
            assert_eq!(ruler.ruler_object_code, object.code);
        }
        sqlx::query("DELETE FROM astral_interpretation_generation_payloads WHERE chart_calculation_id = $1 AND product_code = 'basic'")
            .bind(a.chart_calculation_id).execute(&test_pool).await.unwrap();
        assert_eq!(count(&test_pool, &test_label).await, (1, 0, 0));
        let (c, d) = tokio::join!(
            service.calculate_candidate(req.clone(), opts.clone()),
            service.calculate_candidate(req.clone(), opts),
        );
        compare_results(&a, &c.unwrap());
        compare_results(&a, &d.unwrap());
        assert_eq!(count(&test_pool, &test_label).await, (1, 1, 1));
        let english = service.calculate_candidate(req.clone(), projection("en", &test_label)).await.unwrap();
        assert_eq!(english.chart_calculation_id, a.chart_calculation_id);
        assert_eq!(english.facts, a.facts);
        assert_eq!(count(&test_pool, &test_label).await, (1, 2, 2));
        let mut modern = req;
        modern.selection.astrology_profile = AstrologyProfile::Modern;
        assert!(service.calculate_candidate(modern.clone(), projection("fr", &test_label)).await.is_err());
        let mut unkeyed = projection("fr", &test_label);
        unkeyed.client_idempotency_key = None;
        let modern = service.calculate_candidate(modern, unkeyed).await.unwrap();
        assert_ne!(modern.chart_calculation_id, a.chart_calculation_id);
        assert_ne!(modern.identity.calculation_profile_version_id, a.identity.calculation_profile_version_id);
        assert_eq!(count(&test_pool, &test_label).await, (2, 3, 2));
    }).await;
}

#[tokio::test]
async fn conjunction_witnesses_survive_projection_and_replay() {
    let (setup, repo) = super::setup().await;
    let pool = repo.pool().clone();
    let label = unique_label();
    let test_pool = pool.clone();
    let test_label = label.clone();
    guarded(pool, label, async move {
        let service = service(&test_pool, ephemeris_path(), RuntimeOptions::default());
        let cases = super::matrix();
        for case in [&cases[2], &cases[4]] {
            for profile in [AstrologyProfile::Traditional, AstrologyProfile::Modern] {
                let req = request(
                    case,
                    setup.context.reference_version_id,
                    profile,
                    &test_label,
                );
                let key = format!("{}-{}-{}", test_label, case.code, profile.code());
                let opts = projection("fr", &key);
                let first = service
                    .calculate_candidate(req.clone(), opts.clone())
                    .await
                    .unwrap();
                let linked = astral_calculator::application::chart_context::load_validated_linked_candidate(
                    &repo, &setup.repo, Arc::new(SwissEphemerisEngine::new(ephemeris_path())),
                    first.chart_calculation_id, &req.selection, &RuntimeOptions::default(),
                    &opts.client_scope,
                ).await.unwrap();
                assert_eq!(first.facts, linked.facts);
                let target = if case.code == "C" { "moon" } else { "saturn" };
                let matches_pair = |source: &str, target_code: &str| {
                    (source == "sun" && target_code == target)
                        || (source == target && target_code == "sun")
                };
                let fact = first
                    .facts
                    .aspects
                    .iter()
                    .find(|a| {
                        a.aspect_code == "conjunction"
                            && matches_pair(&a.source_object_code, &a.target_object_code)
                    })
                    .expect("conjunction fact");
                assert!(fact.primary_valence.is_none());
                assert!(fact.intensity_modifier.is_none());
                let mut tx = astral_calculator::application::ports::CalculationTransactionManager::begin(&repo).await.unwrap();
                let stored = astral_calculator::application::ports::CandidateChartStore::read_candidate_in_tx(
                    &repo, &mut tx, first.chart_calculation_id,
                ).await.unwrap().unwrap();
                assert_eq!(first.facts, stored.facts);
                let projected = astral_calculator::application::ports::CandidateChartStore::projection_aspects_in_tx(
                    &repo, &mut tx, first.chart_calculation_id,
                ).await.unwrap();
                let enriched = projected.iter().find(|a| a.aspect_id == fact.aspect_id
                    && a.source_chart_object_id == fact.source_chart_object_id
                    && a.target_chart_object_id == fact.target_chart_object_id).unwrap();
                assert!(enriched.primary_valence.is_none());
                assert_eq!(enriched.intensity_modifier.as_deref(), Some("amplifying"));
                tx.rollback().await.unwrap();
                let signal = first
                    .payload
                    .signals
                    .iter()
                    .find(|s| {
                        let Some(e) = s.evidence.as_ref() else {
                            return false;
                        };
                        e["aspect_code"] == "conjunction"
                            && matches_pair(
                                e["source_object_code"].as_str().unwrap_or_default(),
                                e["target_object_code"].as_str().unwrap_or_default(),
                            )
                    })
                    .expect("selected conjunction");
                let context = signal.aspect_context.as_ref().expect("aspect context");
                assert!(context["primary_valence"].is_null());
                assert_eq!(context["intensity_modifier"], "amplifying");
                let replay = service.calculate_candidate(req, opts).await.unwrap();
                compare_results(&first, &replay);
            }
        }
        assert_eq!(count(&test_pool, &test_label).await, (4, 4, 1));
    })
    .await;
}

#[tokio::test]
async fn changed_engine_version_does_not_reuse_same_client_key() {
    let (setup, repo) = super::setup().await;
    let pool = repo.pool().clone();
    let label = unique_label();
    let test_pool = pool.clone();
    let test_label = label.clone();
    guarded(pool, label, async move {
        let req = request(
            &super::matrix()[0],
            setup.context.reference_version_id,
            AstrologyProfile::Traditional,
            &test_label,
        );
        let original = service(&test_pool, ephemeris_path(), RuntimeOptions::default());
        let first = original
            .calculate_candidate(req.clone(), projection("fr", &test_label))
            .await
            .unwrap();
        let mut options = RuntimeOptions::default();
        options.engine_version.push_str("-p5-test");
        let changed = service(&test_pool, ephemeris_path(), options);
        assert!(changed
            .calculate_candidate(req.clone(), projection("fr", &test_label))
            .await
            .is_err());
        let mut unkeyed = projection("fr", &test_label);
        unkeyed.client_idempotency_key = None;
        let next = changed.calculate_candidate(req, unkeyed).await.unwrap();
        assert_ne!(first.chart_calculation_id, next.chart_calculation_id);
        assert_eq!(count(&test_pool, &test_label).await, (2, 2, 1));
    })
    .await;
}

#[tokio::test]
async fn client_scopes_do_not_share_a_chart_for_the_same_key() {
    let (setup, repo) = super::setup().await;
    let pool = repo.pool().clone();
    let label = unique_label();
    let test_pool = pool.clone();
    let test_label = label.clone();
    guarded(pool, label, async move {
        let service = service(&test_pool, ephemeris_path(), RuntimeOptions::default());
        let req = request(
            &super::matrix()[1],
            setup.context.reference_version_id,
            AstrologyProfile::Traditional,
            &test_label,
        );
        let first = service
            .calculate_candidate(req.clone(), projection("fr", &test_label))
            .await
            .unwrap();
        let mut other = projection("fr", &test_label);
        other.client_scope = "p5-recette-other-client".into();
        let second = service
            .calculate_candidate(req, other.clone())
            .await
            .unwrap();
        assert_ne!(first.chart_calculation_id, second.chart_calculation_id);
        let replay = service
            .calculate_candidate(
                request(
                    &super::matrix()[1],
                    setup.context.reference_version_id,
                    AstrologyProfile::Traditional,
                    &test_label,
                ),
                other,
            )
            .await
            .unwrap();
        compare_results(&second, &replay);
        assert_eq!(count(&test_pool, &test_label).await, (2, 2, 1));
    })
    .await;
}

#[tokio::test]
async fn linked_charts_reject_legacy_profile_version_and_scope_mismatches() {
    use astral_calculator::application::chart_context::load_validated_linked_candidate;
    use astral_calculator::features::horoscope::HoroscopeCalculationRequest;
    use serde_json::json;

    let (setup, repo) = super::setup().await;
    let pool = repo.pool().clone();
    let label = unique_label();
    let test_pool = pool.clone();
    let test_label = label.clone();
    guarded(pool, label, async move {
        let service = service(&test_pool, ephemeris_path(), RuntimeOptions::default());
        let req = request(
            &super::matrix()[1],
            setup.context.reference_version_id,
            AstrologyProfile::Traditional,
            &test_label,
        );
        let first = service
            .calculate_candidate(req.clone(), projection("fr", &test_label))
            .await
            .unwrap();
        let horoscope = |id: i32| {
            let input: HoroscopeCalculationRequest = serde_json::from_value(json!({
                "contract_version": "test", "service_code": "horoscope",
                "period": {"date": "2000-01-02", "timezone": "UTC"},
                "chart_calculation_id": id.to_string(), "slots": []
            }))
            .unwrap();
            CandidateRequest {
                subject_label: None,
                selection: req.selection.clone(),
                input,
            }
        };
        assert!(HoroscopeCalculationRequest::prepare_candidate(
            &setup.repo,
            &repo,
            &horoscope(first.chart_calculation_id)
        )
        .await
        .is_ok());
        let mut wrong_profile = horoscope(first.chart_calculation_id);
        wrong_profile.selection.astrology_profile = AstrologyProfile::Modern;
        assert!(
            HoroscopeCalculationRequest::prepare_candidate(&setup.repo, &repo, &wrong_profile)
                .await
                .is_err()
        );
        let mut wrong_version = horoscope(first.chart_calculation_id);
        wrong_version.selection.reference_version_id += 1;
        assert!(
            HoroscopeCalculationRequest::prepare_candidate(&setup.repo, &repo, &wrong_version)
                .await
                .is_err()
        );

        let engine = Arc::new(SwissEphemerisEngine::new(ephemeris_path()));
        let load = |id, options, scope: &'static str| {
            load_validated_linked_candidate(
                &repo,
                &setup.repo,
                engine.clone(),
                id,
                &req.selection,
                options,
                scope,
            )
        };
        let options = RuntimeOptions::default();
        let linked = load(first.chart_calculation_id, &options, "p5-recette-client")
            .await
            .unwrap();
        assert_eq!(first.facts, linked.facts);
        assert!(load(first.chart_calculation_id, &options, "another-client")
            .await
            .is_err());
        let mut changed = options.clone();
        changed.engine_version.push_str("-other");
        assert!(
            load(first.chart_calculation_id, &changed, "p5-recette-client")
                .await
                .is_err()
        );

        let legacy: i32 = sqlx::query_scalar(
            "INSERT INTO astral_chart_calculations
             (reference_version_id, chart_type, status, input_hash, idempotency_key,
              execution_attempt, input_data_json, subject_label, engine_version,
              ephemeris_version, started_at, heartbeat_at, finished_at)
             SELECT reference_version_id, chart_type, status, input_hash,
               idempotency_key || '-legacy', execution_attempt, input_data_json,
               subject_label, engine_version, ephemeris_version, now(), now(), now()
             FROM astral_chart_calculations WHERE id = $1 RETURNING id",
        )
        .bind(first.chart_calculation_id)
        .fetch_one(&test_pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO astral_calculated_chart_object_positions
             (chart_calculation_id, chart_object_id, zodiacal_reference_system_id,
              coordinate_reference_system_id, sign_id, house_id, motion_state_id,
              horizon_position_id, longitude_deg, latitude_deg, apparent_speed_deg_per_day,
              altitude_deg, is_visible, facts_json)
             SELECT $1, chart_object_id, zodiacal_reference_system_id,
              coordinate_reference_system_id, sign_id, house_id, motion_state_id,
              horizon_position_id, longitude_deg, latitude_deg, apparent_speed_deg_per_day,
              altitude_deg, is_visible, facts_json
             FROM astral_calculated_chart_object_positions WHERE chart_calculation_id = $2",
        )
        .bind(legacy)
        .bind(first.chart_calculation_id)
        .execute(&test_pool)
        .await
        .unwrap();
        use astral_calculator::application::ports::CandidateChartStore;
        assert_eq!(
            repo.positions_for_payload(legacy).await.unwrap().len(),
            first.facts.positions.len()
        );
        assert!(repo.natal_input_for_calculation(legacy).await.is_ok());
        assert!(repo
            .positions_for_payload(first.chart_calculation_id)
            .await
            .unwrap()
            .is_empty());
        assert!(repo
            .natal_input_for_calculation(first.chart_calculation_id)
            .await
            .is_err());
        assert!(repo
            .aspects_for_payload(first.chart_calculation_id)
            .await
            .is_err());
        let mut tx =
            astral_calculator::application::ports::CalculationTransactionManager::begin(&repo)
                .await
                .unwrap();
        assert!(repo
            .read_candidate_in_tx(&mut tx, first.chart_calculation_id)
            .await
            .unwrap()
            .is_some());
        assert!(repo
            .read_candidate_in_tx(&mut tx, legacy)
            .await
            .unwrap()
            .is_none());
        tx.rollback().await.unwrap();
        assert!(HoroscopeCalculationRequest::prepare_candidate(
            &setup.repo,
            &repo,
            &horoscope(legacy)
        )
        .await
        .is_err());
        assert!(load(legacy, &options, "p5-recette-client").await.is_err());
    })
    .await;
}
