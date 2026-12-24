use std::path::PathBuf;

use astral_calculator::astrology::ephemeris::SwissEphemerisEngine;
use astral_calculator::domain::{CandidateBirth, CandidateRequest, RuntimeOptions};
use astral_calculator::features::natal::application::natal_calculation_service::CandidateProjectionOptions;
use astral_calculator::runtime::{build_runtime_service, ChartCalculationRuntimeService};
use serde_json::json;
use sqlx::PgPool;

pub(super) struct Setup {
    pub pool: PgPool,
    pub version: i32,
    pub facade: ChartCalculationRuntimeService<SwissEphemerisEngine>,
    pub ephe: PathBuf,
}

impl Setup {
    pub async fn new() -> Self {
        let expected = std::env::var("ASTRAL_CALCULATION_TEST_DATABASE").unwrap();
        assert!(expected.starts_with('p') && expected.contains('_'));
        let url = std::env::var("DATABASE_URL").unwrap();

        let pool = PgPool::connect(&url).await.unwrap();
        let identity: (String, String) =
            sqlx::query_as("SELECT current_database(), current_schema()")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(identity.0, expected);
        assert_eq!(identity.1, "public");

        let version = sqlx::query_scalar(
            "SELECT id FROM astral_reference_versions WHERE version='calculation_2026_v1'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let ephe = PathBuf::from(std::env::var_os("ASTRAL_EPHEMERIS_PATH").unwrap());
        let facade = build_runtime_service(
            pool.clone(),
            SwissEphemerisEngine::new(&ephe),
            RuntimeOptions::default(),
        );
        Self {
            pool,
            version,
            facade,
            ephe,
        }
    }

    pub fn request(&self, school: &str) -> CandidateRequest<CandidateBirth> {
        serde_json::from_value(json!({
            "subject_label": null,
            "selection": {"astrology_profile": school, "reference_version_id": self.version, "interpretation_profile_code": "natal_basic"},
            "input": {
                "date": "2000-01-01",
                "precision": {"precision": "exact", "time": "12:00:00", "timezone": "UTC"},
                "location": {"latitude_deg": 48.8566, "longitude_deg": 2.3522},
                "systems": {"zodiacal_reference_system": "tropical", "coordinate_reference_system": "geocentric", "house_system": "placidus"}
            }
        })).unwrap()
    }
}

pub(super) fn projection(scope: &str, product: &str) -> CandidateProjectionOptions {
    CandidateProjectionOptions {
        client_scope: scope.into(),
        product_code: product.into(),
        language_code: "fr".into(),
        client_idempotency_key: None,
    }
}
