use serde_json::Value;
use sqlx::PgPool;

use super::RunPersistence;

const SERVICE_CATALOG: &str = include_str!("../../../../../json_db/llm_integration_services.json");

impl RunPersistence {
    /// Vérifie les prérequis sans modifier les références installées.
    pub async fn ensure_schema(&self) -> Result<(), sqlx::Error> {
        self.verify_schema().await
    }

    /// Les deux modes de démarrage exigent une installation complète.
    pub async fn verify_schema(&self) -> Result<(), sqlx::Error> {
        let catalog: Value = serde_json::from_str(SERVICE_CATALOG)
            .map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
        let rows = catalog
            .get("data")
            .ok_or_else(|| sqlx::Error::Protocol("Catalogue de services source absent".into()))?;
        if !schema_ready(&self.pool, rows).await? {
            return Err(sqlx::Error::Protocol(
                "Révision ou catalogue de calcul incompatible".into(),
            ));
        }
        Ok(())
    }
}

async fn schema_ready(pool: &PgPool, catalog: &Value) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT public.astral_calculation_admission_ready($1)")
        .bind(catalog)
        .fetch_one(pool)
        .await
}
