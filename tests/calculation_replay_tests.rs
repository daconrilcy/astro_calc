mod calculation_geometry_support;
mod calculation_replay_faults;
mod calculation_replay_service;

use astral_calculator::application::chart_context::CandidateChartReader;
use astral_calculator::application::ports::{
    CalculationTransactionManager, CandidateChartStore, CandidateFactIdentity,
    CandidateFactProvenance, CandidateSourceIdentity, NewCandidateChart,
};
use astral_calculator::domain::{AstrologyProfile, BasicPayload, CivilPrecision, RuntimeOptions};
use sha2::{Digest, Sha256};
use sqlx::postgres::PgPoolOptions;

use astral_calculator::infra::db::calculation_repository::CalculationRepository;
use calculation_geometry_support::{matrix, refresh_aspects, relocate, Setup};

async fn setup() -> (Setup, CalculationRepository) {
    let url = std::env::var("DATABASE_URL").expect("isolated recipe database required");
    let pool = PgPoolOptions::new()
        .max_connections(4)
        .connect(&url)
        .await
        .unwrap();
    let identity: (String, String) = sqlx::query_as("SELECT current_database(), current_schema()")
        .fetch_one(&pool)
        .await
        .unwrap();
    let expected = std::env::var("ASTRAL_CALCULATION_TEST_DATABASE")
        .expect("explicit isolated recipe database name required");
    let valid_name = expected.split_once('_').is_some_and(|(prefix, suffix)| {
        prefix
            .strip_prefix('p')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            && !suffix.is_empty()
    });
    assert!(valid_name);
    assert_eq!(identity.0, expected);
    assert_eq!(identity.1, "public");
    let repo = CalculationRepository::new(pool);
    (Setup::new().await, repo)
}

fn provenance(
    setup: &Setup,
    input: &astral_calculator::domain::NatalChartInput,
) -> CandidateFactProvenance {
    let bodies: Vec<_> = setup
        .context
        .chart_objects
        .iter()
        .filter_map(|o| o.swe_id)
        .collect();
    let samples = setup
        .engine
        .geocentric_samples(input.birth_datetime_utc, &bodies)
        .unwrap();
    let sources = samples
        .positions
        .into_iter()
        .map(|sample| {
            let content = std::fs::read(&sample.source_file).unwrap();
            CandidateSourceIdentity {
                body: sample.body,
                file_name: sample
                    .source_file
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
                content_sha256: hex::encode(Sha256::digest(content)),
                coverage_tt: sample.coverage_tt,
                denum: sample.denum,
            }
        })
        .collect();
    CandidateFactProvenance {
        astrology_profile: AstrologyProfile::Traditional,
        civil_precision: CivilPrecision::Exact {
            time: input.birth_datetime_utc.time(),
            timezone: "UTC".into(),
            utc_offset_seconds: Some(0),
        },
        time_model: "swiss_utc_to_jd".into(),
        tzdb_version: "test-utc".into(),
        jd_tt: samples.jd_tt,
        jd_ut1: samples.jd_ut1,
        sources,
    }
}

#[tokio::test]
async fn facts_replay_exactly_and_reject_missing_tail() {
    let (setup, repo) = setup().await;
    let case = &matrix()[1];
    assert_eq!(case.code, "B");
    let input = setup.input(case).await;
    let mut facts = setup.chart(&input);
    refresh_aspects(&mut facts, &setup, &setup.profiles[0]);
    // Values adjacent to zero and a decision boundary must survive PostgreSQL unchanged.
    let (positions, cusps) = (&mut facts.positions, &facts.house_cusps);
    relocate(&mut positions[0], f64::from_bits(1), &setup, cusps);
    let aspects = facts.aspects.len();
    assert!(aspects > 0);
    facts.aspects[0].orb_deg = f64::from_bits(4.0_f64.to_bits() - 1);
    let options = RuntimeOptions::default();
    let key = format!(
        "p5-replay-roundtrip-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let mut tx = repo.begin().await.unwrap();
    let projection = repo
        .candidate_projection_reference(&mut tx, input.reference_version_id)
        .await
        .unwrap();
    let identity = CandidateFactIdentity {
        calculation_profile_version_id: setup.profiles[0].profile.id,
        projection_reference_version_id: projection,
        provenance: provenance(&setup, &input),
    };
    let id = repo
        .insert_candidate(
            &mut tx,
            NewCandidateChart {
                input: &input,
                options: &options,
                input_hash: "replay-test",
                idempotency_key: &key,
                execution_attempt: 1,
                identity: &identity,
            },
        )
        .await
        .unwrap();
    repo.persist_facts(&mut tx, id, &facts).await.unwrap();
    let payload: BasicPayload = serde_json::from_value(serde_json::json!({
        "product_code": "basic", "chart_calculation_id": id,
        "reference_version_id": input.reference_version_id,
        "birth_datetime_utc": input.birth_datetime_utc,
        "positions": [], "signals": []
    }))
    .unwrap();
    let mut other = payload.clone();
    other.product_code = "premium".into();
    repo.persist_candidate_payload(&mut tx, projection, "basic", None, &payload)
        .await
        .unwrap();
    repo.persist_candidate_payload(&mut tx, projection, "premium", None, &other)
        .await
        .unwrap();
    let mut wrong = payload.clone();
    wrong.reference_version_id = projection;
    assert!(repo
        .persist_candidate_payload(&mut tx, projection, "basic", None, &wrong)
        .await
        .is_err());
    repo.mark_completed(&mut tx, id).await.unwrap();
    tx.commit().await.unwrap();
    let linked = repo.linked_chart_identity(id).await.unwrap();
    assert_eq!(linked.astrology_profile, AstrologyProfile::Traditional);
    let mut tx = repo.begin().await.unwrap();
    assert_eq!(
        repo.candidate_payload_in_tx(&mut tx, id, "basic", None)
            .await
            .unwrap()
            .unwrap()
            .product_code,
        "basic"
    );
    assert_eq!(
        repo.candidate_payload_in_tx(&mut tx, id, "premium", None)
            .await
            .unwrap()
            .unwrap()
            .product_code,
        "premium"
    );
    let replay = repo
        .read_candidate_in_tx(&mut tx, id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(replay.facts, facts);
    assert_eq!(replay.facts.positions[0].longitude_deg.to_bits(), 1);
    assert_eq!(
        replay.facts.aspects[0].orb_deg.to_bits(),
        facts.aspects[0].orb_deg.to_bits()
    );
    assert!(replay.facts.aspects[0].orb_deg <= 4.0);
    let projected = repo.projection_aspects_in_tx(&mut tx, id).await.unwrap();
    assert_eq!(projected.len(), aspects);
    for (raw, mut enriched) in facts.aspects.iter().zip(projected) {
        enriched.primary_valence = raw.primary_valence.clone();
        enriched.intensity_modifier = raw.intensity_modifier.clone();
        enriched.secondary_effect = raw.secondary_effect.clone();
        enriched.valence_family = raw.valence_family.clone();
        enriched.valence_is_tonal = raw.valence_is_tonal;
        enriched.valence_is_intensity_modifier = raw.valence_is_intensity_modifier;
        assert_eq!(&enriched, raw);
    }
    sqlx::query(
        "DELETE FROM astral_calculated_aspects WHERE chart_calculation_id = $1 AND fact_snapshot_json->>'ordinal' = $2",
    ).bind(id).bind((aspects - 1).to_string()).execute(&mut *tx).await.unwrap();
    assert!(repo.read_candidate_in_tx(&mut tx, id).await.is_err());
    tx.rollback().await.unwrap();
    let mut tx = repo.begin().await.unwrap();
    sqlx::query("DELETE FROM astral_calculated_house_cusps WHERE chart_calculation_id = $1 AND house_id = $2")
        .bind(id).bind(facts.house_cusps[11].house_id).execute(&mut *tx).await.unwrap();
    assert!(repo.read_candidate_in_tx(&mut tx, id).await.is_err());
    tx.rollback().await.unwrap();
    let mut tx = repo.begin().await.unwrap();
    sqlx::query("UPDATE astral_interpretation_generation_payloads SET reference_version_id = $2 WHERE chart_calculation_id = $1 AND product_code = 'basic'")
        .bind(id).bind(input.reference_version_id).execute(&mut *tx).await.unwrap();
    assert!(repo
        .candidate_payload_in_tx(&mut tx, id, "basic", None)
        .await
        .is_err());
    assert!(repo
        .candidate_payload_in_tx(&mut tx, id, "premium", None)
        .await
        .unwrap()
        .is_some());
    tx.rollback().await.unwrap();
    cleanup(&repo, id, &key).await;
}

async fn cleanup(repo: &CalculationRepository, id: i32, key: &str) {
    let mut tx = repo.begin().await.unwrap();
    for table in [
        "astral_calculated_aspects",
        "astral_calculated_chart_object_positions",
        "astral_calculated_house_cusps",
        "astral_interpretation_generation_payloads",
    ] {
        let query = format!("DELETE FROM {table} WHERE chart_calculation_id IN (SELECT id FROM astral_chart_calculations WHERE id = $1 AND idempotency_key = $2)");
        sqlx::query(&query)
            .bind(id)
            .bind(key)
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    let deleted =
        sqlx::query("DELETE FROM astral_chart_calculations WHERE id = $1 AND idempotency_key = $2")
            .bind(id)
            .bind(key)
            .execute(&mut *tx)
            .await
            .unwrap();
    assert_eq!(deleted.rows_affected(), 1);
    tx.commit().await.unwrap();
}

#[tokio::test]
async fn failed_fact_write_rolls_back_header_and_all_facts() {
    let (setup, repo) = setup().await;
    let input = setup.input(&matrix()[1]).await;
    let mut facts = setup.chart(&input);
    refresh_aspects(&mut facts, &setup, &setup.profiles[0]);
    assert!(!facts.aspects.is_empty());
    facts.aspects.last_mut().unwrap().aspect_id = -1;
    let options = RuntimeOptions::default();
    let mut tx = repo.begin().await.unwrap();
    let projection = repo
        .candidate_projection_reference(&mut tx, input.reference_version_id)
        .await
        .unwrap();
    let identity = CandidateFactIdentity {
        calculation_profile_version_id: setup.profiles[0].profile.id,
        projection_reference_version_id: projection,
        provenance: provenance(&setup, &input),
    };
    let id = repo
        .insert_candidate(
            &mut tx,
            NewCandidateChart {
                input: &input,
                options: &options,
                input_hash: "replay-test",
                idempotency_key: "p5-replay-rollback",
                execution_attempt: 1,
                identity: &identity,
            },
        )
        .await
        .unwrap();
    assert!(repo.persist_facts(&mut tx, id, &facts).await.is_err());
    tx.rollback().await.unwrap();
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM astral_chart_calculations WHERE idempotency_key = 'p5-replay-rollback'",
    ).fetch_one(repo.pool()).await.unwrap();
    assert_eq!(count, 0);
}
