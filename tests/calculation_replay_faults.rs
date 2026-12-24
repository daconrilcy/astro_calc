use super::calculation_replay_service::{
    clean, count, ephemeris_path, guarded, projection, request, service, unique_label,
};
use std::path::PathBuf;
use std::sync::Arc;

use astral_calculator::application::ports::CandidateChartStore;
use astral_calculator::domain::{AstrologyProfile, RuntimeOptions};
use astral_calculator::infra::db::calculation_repository::CalculationRepository;
use sqlx::PgPool;

const PROJECTION_LOCK: i64 = 57_123_421;

#[tokio::test]
async fn changed_systems_refuse_candidate_reads_until_restored() {
    use astral_calculator::application::ports::CalculationTransactionManager;
    let (setup, repo) = super::setup().await;
    let pool = repo.pool().clone();
    let label = unique_label();
    let test_label = label.clone();
    guarded(pool.clone(), label, async move {
        let req = request(&super::matrix()[1], setup.context.reference_version_id,
            AstrologyProfile::Traditional, &test_label);
        let options = RuntimeOptions::default();
        let good = service(&pool, ephemeris_path(), options.clone());
        let result = good.calculate_candidate(req.clone(), projection("fr", &test_label)).await.unwrap();
        for update in [
            "UPDATE astral_house_systems SET calculation_engine_code = 'equal' WHERE code = 'placidus'",
            "UPDATE astral_coordinate_reference_systems SET key = 'changed_geocentric' WHERE key = 'geocentric'",
            "UPDATE astral_zodiacal_reference_systems SET key = 'changed_tropical' WHERE key = 'tropical'",
        ] {
            let mut tx = repo.begin().await.unwrap();
            sqlx::query(update).execute(&mut *tx).await.unwrap();
            let ready: (bool, bool) = sqlx::query_as(
                "SELECT astral_calculation_catalog_ready(), astral_projection_binding_ready()",
            ).fetch_one(&mut *tx).await.unwrap();
            assert_eq!(ready, (false, false));
            assert!(repo.candidate_projection_reference(&mut tx, req.selection.reference_version_id).await.is_err());
            assert!(repo.read_candidate_in_tx(&mut tx, result.chart_calculation_id).await.is_err());
            tx.rollback().await.unwrap();
        }
        let replay = good.calculate_candidate(req.clone(), projection("fr", &test_label)).await.unwrap();
        assert_eq!(result.facts, replay.facts);
        let linked = astral_calculator::application::chart_context::load_validated_linked_candidate(
            &repo, &setup.repo,
            Arc::new(astral_calculator::astrology::ephemeris::SwissEphemerisEngine::new(ephemeris_path())),
            result.chart_calculation_id, &req.selection, &options, "p5-recette-client",
        ).await.unwrap();
        assert_eq!(result.facts, linked.facts);
    }).await;
}

struct MissingAspect(astral_calculator::astrology::ephemeris::SwissEphemerisEngine);

impl astral_calculator::astrology::ephemeris::EphemerisEngine for MissingAspect {
    fn geocentric_samples(
        &self,
        instant: chrono::DateTime<chrono::Utc>,
        bodies: &[i32],
    ) -> Result<
        astral_calculator::astrology::ephemeris::GeocentricSamples,
        astral_calculator::shared::error::RuntimeError,
    > {
        self.0.geocentric_samples(instant, bodies)
    }

    fn calculate_chart(
        &self,
        input: &astral_calculator::domain::NatalChartInput,
        objects: &[astral_calculator::domain::ChartObject],
        aspects: &[astral_calculator::domain::AspectDefinition],
        houses: &astral_calculator::domain::HouseSystem,
        refs: &astral_calculator::domain::CalculationReferenceData,
    ) -> Result<
        astral_calculator::domain::CalculatedChartFacts,
        astral_calculator::shared::error::RuntimeError,
    > {
        self.0
            .calculate_chart(input, objects, aspects, houses, refs)
    }

    fn calculate_profile_chart(
        &self,
        input: &astral_calculator::domain::NatalChartInput,
        objects: &[astral_calculator::domain::ChartObject],
        aspects: &[astral_calculator::domain::AspectDefinition],
        houses: Option<&astral_calculator::domain::HouseSystem>,
        refs: &astral_calculator::domain::CalculationReferenceData,
        profile: &astral_calculator::domain::CalculationProfileSnapshot,
        context: astral_calculator::astrology::profile::ProfileContext,
    ) -> Result<
        astral_calculator::domain::CalculatedChartFacts,
        astral_calculator::shared::error::RuntimeError,
    > {
        let mut facts = self
            .0
            .calculate_profile_chart(input, objects, aspects, houses, refs, profile, context)?;
        assert!(facts.aspects.pop().is_some());
        Ok(facts)
    }
}

#[tokio::test]
async fn invalid_first_facts_never_commit_and_corrupt_facts_never_replay() {
    use astral_calculator::application::chart_context::load_validated_linked_candidate;
    use astral_calculator::features::natal::application::NatalCalculationService;
    use astral_calculator::infra::db::{
        catalog_repository::CatalogRepository, reference_repository::ReferenceRepository,
    };
    let (setup, repo) = super::setup().await;
    let pool = repo.pool().clone();
    let label = unique_label();
    let test_pool = pool.clone();
    let test_label = label.clone();
    guarded(pool, label, async move {
        let req = request(&super::matrix()[1], setup.context.reference_version_id,
            AstrologyProfile::Traditional, &test_label);
        let options = RuntimeOptions::default();
        let broken = NatalCalculationService::new(CalculationRepository::new(test_pool.clone()),
            CatalogRepository::new(test_pool.clone()), ReferenceRepository::new(test_pool.clone()),
            Arc::new(MissingAspect(astral_calculator::astrology::ephemeris::SwissEphemerisEngine::new(ephemeris_path()))),
            options.clone());
        assert!(broken.calculate_candidate(req.clone(), projection("fr", &test_label)).await.is_err());
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM astral_chart_calculations WHERE subject_label = $1")
            .bind(&test_label).fetch_one(&test_pool).await.unwrap();
        assert_eq!(count, 0);
        let good = service(&test_pool, ephemeris_path(), options.clone());
        let result = good.calculate_candidate(req.clone(), projection("fr", &test_label)).await.unwrap();
        let row: (i32, serde_json::Value) = sqlx::query_as(
            "SELECT id, fact_snapshot_json FROM astral_calculated_aspects WHERE chart_calculation_id = $1 ORDER BY id LIMIT 1",
        ).bind(result.chart_calculation_id).fetch_one(&test_pool).await.unwrap();
        sqlx::query("UPDATE astral_calculated_aspects SET fact_snapshot_json = jsonb_set(fact_snapshot_json, '{fact,aspect_code}', '\"invalid-aspect\"'::jsonb) WHERE id = $1")
            .bind(row.0).execute(&test_pool).await.unwrap();
        let mut tx = astral_calculator::application::ports::CalculationTransactionManager::begin(&repo).await.unwrap();
        assert!(repo.read_candidate_in_tx(&mut tx, result.chart_calculation_id).await.unwrap().is_some());
        tx.rollback().await.unwrap();
        assert!(good.calculate_candidate(req.clone(), projection("fr", &test_label)).await.is_err());
        assert!(load_validated_linked_candidate(&repo, &setup.repo,
            Arc::new(astral_calculator::astrology::ephemeris::SwissEphemerisEngine::new(ephemeris_path())),
            result.chart_calculation_id, &req.selection, &options, "p5-recette-client").await.is_err());
        sqlx::query("UPDATE astral_calculated_aspects SET fact_snapshot_json = $2 WHERE id = $1")
            .bind(row.0).bind(row.1).execute(&test_pool).await.unwrap();
        let replay = good.calculate_candidate(req, projection("fr", &test_label)).await.unwrap();
        assert_eq!(replay.facts, result.facts);
    }).await;
}

async fn install_fault(pool: &PgPool, label: &str) {
    let sql = format!(
        "CREATE FUNCTION p5_recette_projection_fault() RETURNS trigger LANGUAGE plpgsql AS $$
         DECLARE label text;
         BEGIN
           SELECT subject_label INTO label FROM astral_chart_calculations
             WHERE id = NEW.chart_calculation_id;
           IF label = '{label}' AND NEW.language_id =
             (SELECT id FROM languages WHERE code = 'fr') THEN
             RAISE EXCEPTION 'p5 recette projection failure';
           END IF;
           IF label = '{label}' AND NEW.language_id =
             (SELECT id FROM languages WHERE code = 'en') THEN
             PERFORM pg_advisory_xact_lock({PROJECTION_LOCK});
           END IF;
           RETURN NEW;
         END $$;
         CREATE TRIGGER p5_recette_projection_fault BEFORE INSERT
           ON astral_interpretation_generation_payloads FOR EACH ROW
           EXECUTE FUNCTION p5_recette_projection_fault()"
    );
    sqlx::raw_sql(&sql).execute(pool).await.unwrap();
}

async fn remove_fault(pool: &PgPool) {
    sqlx::raw_sql(
        "DROP TRIGGER p5_recette_projection_fault ON astral_interpretation_generation_payloads;
         DROP FUNCTION p5_recette_projection_fault()",
    )
    .execute(pool)
    .await
    .unwrap();
}

async fn wait_for_projection_lock(pool: &PgPool) {
    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            let waiting: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pg_locks
                 WHERE locktype = 'advisory' AND objid = $1::oid AND NOT granted)",
            )
            .bind(PROJECTION_LOCK)
            .fetch_one(pool)
            .await
            .unwrap();
            if waiting {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("projection did not reach the post-commit lock");
}

#[tokio::test]
async fn projection_failure_and_client_disconnect_after_fact_commit() {
    let (setup, repo) = super::setup().await;
    let pool = repo.pool().clone();
    let label = unique_label();
    install_fault(&pool, &label).await;
    let test_pool = pool.clone();
    let test_label = label.clone();
    let outcome = tokio::spawn(async move {
        let service = Arc::new(service(&test_pool, ephemeris_path(), RuntimeOptions::default()));
        let req = request(&super::matrix()[1], setup.context.reference_version_id,
            AstrologyProfile::Traditional, &test_label);
        assert!(service.calculate_candidate(req.clone(), projection("fr", &test_label)).await.is_err());
        assert_eq!(count(&test_pool, &test_label).await, (1, 0, 0));
        let completed: i32 = sqlx::query_scalar(
            "SELECT id FROM astral_chart_calculations
             WHERE subject_label = $1 AND status = 'completed' AND fact_version = 'calculated_chart_v2'",
        ).bind(&test_label).fetch_one(&test_pool).await.unwrap();
        let repo = CalculationRepository::new(test_pool.clone());
        let mut tx = astral_calculator::application::ports::CalculationTransactionManager::begin(&repo).await.unwrap();
        let committed = CandidateChartStore::read_candidate_in_tx(&repo, &mut tx, completed)
            .await.unwrap().expect("committed facts");
        tx.rollback().await.unwrap();
        assert_eq!(committed.facts.house_cusps.len(), 12);
        let mut blocker = test_pool.begin().await.unwrap();
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(PROJECTION_LOCK).execute(&mut *blocker).await.unwrap();
        let task = {
            let service = service.clone();
            let req = req.clone();
            let opts = projection("en", &test_label);
            tokio::spawn(async move { service.calculate_candidate(req, opts).await })
        };
        wait_for_projection_lock(&test_pool).await;
        assert_eq!(count(&test_pool, &test_label).await, (1, 0, 0));
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        blocker.rollback().await.unwrap();
        let recovered = service.calculate_candidate(req, projection("en", &test_label)).await.unwrap();
        assert_eq!(recovered.chart_calculation_id, completed);
        assert_eq!(recovered.facts, committed.facts);
        assert_eq!(count(&test_pool, &test_label).await, (1, 1, 1));
    }).await;
    remove_fault(&pool).await;
    clean(&pool, &label).await;
    outcome.unwrap();
}

struct PrivateSources(PathBuf);

impl PrivateSources {
    fn copy() -> Self {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("tmp_target")
            .join(unique_label());
        std::fs::create_dir(&path).unwrap();
        let sources = Self(path);
        for entry in std::fs::read_dir(ephemeris_path()).unwrap() {
            let entry = entry.unwrap();
            if entry.path().extension().is_some_and(|ext| ext == "se1") {
                std::fs::copy(entry.path(), sources.0.join(entry.file_name())).unwrap();
            }
        }
        sources
    }
}

impl Drop for PrivateSources {
    fn drop(&mut self) {
        if self.0.exists() {
            if let Err(error) = std::fs::remove_dir_all(&self.0) {
                eprintln!("Private recipe source cleanup failed: {error}");
            }
        }
    }
}

#[tokio::test]
async fn missing_or_changed_source_never_reuses_existing_chart() {
    let (setup, repo) = super::setup().await;
    let pool = repo.pool().clone();
    let label = unique_label();
    let test_pool = pool.clone();
    let test_label = label.clone();
    guarded(pool, label, async move {
        let sources = PrivateSources::copy();
        let service = service(&test_pool, sources.0.clone(), RuntimeOptions::default());
        let req = request(
            &super::matrix()[1],
            setup.context.reference_version_id,
            AstrologyProfile::Traditional,
            &test_label,
        );
        let opts = projection("fr", &test_label);
        let first = service
            .calculate_candidate(req.clone(), opts.clone())
            .await
            .unwrap();
        let moon = sources.0.join("semo_18.se1");
        std::fs::remove_file(&moon).unwrap();
        assert!(service
            .calculate_candidate(req.clone(), opts.clone())
            .await
            .is_err());
        assert_eq!(count(&test_pool, &test_label).await, (1, 1, 1));
        std::fs::copy(ephemeris_path().join("semo_18.se1"), &moon).unwrap();
        use std::io::Write;
        std::fs::OpenOptions::new()
            .append(true)
            .open(&moon)
            .unwrap()
            .write_all(&[0])
            .unwrap();
        assert!(service.calculate_candidate(req, opts).await.is_err());
        assert_eq!(count(&test_pool, &test_label).await, (1, 1, 1));
        assert_eq!(first.facts.house_cusps.len(), 12);
        std::fs::remove_dir_all(&sources.0)
            .expect("remove private recipe sources after Swiss calls");
    })
    .await;
}

#[tokio::test]
async fn incomplete_persisted_facts_cannot_be_reused() {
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
        let opts = projection("fr", &test_label);
        let first = service
            .calculate_candidate(req.clone(), opts.clone())
            .await
            .unwrap();
        sqlx::query(
            "DELETE FROM astral_calculated_house_cusps
                     WHERE chart_calculation_id = $1 AND house_id = $2",
        )
        .bind(first.chart_calculation_id)
        .bind(first.facts.house_cusps[11].house_id)
        .execute(&test_pool)
        .await
        .unwrap();
        match service.calculate_candidate(req, opts).await {
            Ok(recomputed) => {
                assert_ne!(recomputed.chart_calculation_id, first.chart_calculation_id);
                assert_eq!(recomputed.facts.house_cusps.len(), 12);
            }
            Err(_) => (),
        }
    })
    .await;
}
