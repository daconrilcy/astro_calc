mod calculation_facts_setup;

use astral_calculator::features::natal::application::NatalCalculationService;
use astral_calculator::infra::db::{
    calculation_repository::CalculationRepository, catalog_repository::CatalogRepository,
    reference_repository::ReferenceRepository,
};
use astral_calculator::{astrology::ephemeris::SwissEphemerisEngine, domain::RuntimeOptions};
use calculation_facts_setup::{projection, Setup};
use std::sync::Arc;

#[tokio::test]
async fn candidate_reuse_preserves_facts_and_rejects_conflicting_identity() {
    let setup = Setup::new().await;
    let label = format!(
        "p9-reuse-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let pool = setup.pool.clone();
    let test_label = label.clone();
    let outcome = tokio::spawn(async move {
        let service = NatalCalculationService::new(
            CalculationRepository::new(setup.pool.clone()),
            CatalogRepository::new(setup.pool.clone()),
            ReferenceRepository::new(setup.pool.clone()),
            Arc::new(SwissEphemerisEngine::new(setup.ephe.clone())),
            RuntimeOptions::default(),
        );
        let mut request = setup.request("traditional");
        request.subject_label = Some(test_label.clone());
        let mut options = projection(&test_label, "basic");
        options.client_idempotency_key = Some(test_label.clone());
        let (first, replay) = tokio::join!(
            service.calculate_candidate(request.clone(), options.clone()),
            service.calculate_candidate(request.clone(), options.clone())
        );
        let (first, replay) = (first.unwrap(), replay.unwrap());
        assert_eq!(first.chart_calculation_id, replay.chart_calculation_id);
        assert_eq!(first.facts, replay.facts);
        let facade_facts = setup
            .facade
            .calculate_natal_candidate_facts(request.clone(), options.clone())
            .await
            .unwrap();
        assert_eq!(facade_facts.positions.len(), first.facts.positions.len());
        let mut changed = request.clone();
        changed.selection.astrology_profile = astral_calculator::domain::AstrologyProfile::Modern;
        assert!(service
            .calculate_candidate(changed, options.clone())
            .await
            .is_err());
        let mut other = options;
        other.client_scope = format!("{test_label}-other");
        let isolated = service.calculate_candidate(request, other).await.unwrap();
        assert_ne!(first.chart_calculation_id, isolated.chart_calculation_id);
    })
    .await;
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
            .bind(&label)
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    sqlx::query("DELETE FROM astral_chart_calculations WHERE subject_label = $1")
        .bind(&label)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    outcome.unwrap();
}
