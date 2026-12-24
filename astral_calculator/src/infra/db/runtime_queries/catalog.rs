//! Requetes SQL runtime specialisees.

use super::*;

impl RuntimeQueries {
    /// Load only references used by geometric evidence.
    pub async fn geometric_payload_catalog(
        &self,
        product_code: &str,
        payload_contract_version: &str,
        reference_version_id: i32,
    ) -> Result<BasicPayloadCatalog, RuntimeError> {
        let scoring = self
            .basic_product_scoring_profile(product_code, payload_contract_version)
            .await?;
        let rules = self
            .essential_dignity_rule_references(
                reference_version_id,
                scoring.essential_dignity_score_profile_id,
            )
            .await?;
        let triggers = self.accidental_condition_triggers().await?;
        let accidental = self
            .accidental_scoring_params(scoring.accidental_scoring_params_id)
            .await?;
        let bands = self
            .accidental_overall_polarity_bands(scoring.accidental_scoring_params_id)
            .await?;
        Ok(BasicPayloadCatalog::build(
            scoring,
            rules,
            triggers,
            accidental,
            bands,
            Vec::new(),
            Vec::new(),
        ))
    }

    pub async fn basic_payload_catalog(
        &self,
        product_code: &str,
        payload_contract_version: &str,
        reference_version_id: i32,
    ) -> Result<BasicPayloadCatalog, RuntimeError> {
        let product_scoring = self
            .basic_product_scoring_profile(product_code, payload_contract_version)
            .await?;
        let essential_dignity_rules = self
            .essential_dignity_rule_references(
                reference_version_id,
                product_scoring.essential_dignity_score_profile_id,
            )
            .await?;
        let accidental_triggers = self.accidental_condition_triggers().await?;
        let projection_reason_definitions = self.projection_reason_definitions().await?;
        let projection_label_definitions = self.projection_label_definitions().await?;
        let accidental_scoring = self
            .accidental_scoring_params(product_scoring.accidental_scoring_params_id)
            .await?;
        let accidental_polarity_bands = self
            .accidental_overall_polarity_bands(product_scoring.accidental_scoring_params_id)
            .await?;
        Ok(BasicPayloadCatalog::build(
            product_scoring,
            essential_dignity_rules,
            accidental_triggers,
            accidental_scoring,
            accidental_polarity_bands,
            projection_reason_definitions,
            projection_label_definitions,
        ))
    }

    /// Fonction house_system.
    pub async fn house_system(&self, id: i32) -> Result<HouseSystem, RuntimeError> {
        Ok(sqlx::query_as::<_, HouseSystem>(
            r#"
            SELECT id, code, name, calculation_engine_code
            FROM astral_house_systems
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_one(&self.pool)
        .await?)
    }

    /// Fonction house_systems.
    pub async fn house_systems(&self) -> Result<Vec<HouseSystem>, RuntimeError> {
        Ok(sqlx::query_as::<_, HouseSystem>(
            r#"
            SELECT id, code, name, calculation_engine_code
            FROM astral_house_systems
            WHERE is_active = true
            ORDER BY id
            "#,
        )
        .fetch_all(&self.pool)
        .await?)
    }
}
