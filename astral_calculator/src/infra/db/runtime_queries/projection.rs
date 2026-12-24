//! Requetes SQL runtime specialisees.

use super::*;

impl RuntimeQueries {
    /// Vérifie les libellés nécessaires aux rôles des effets et à la projection.
    pub async fn projection_labels_ready(&self) -> Result<bool, RuntimeError> {
        let catalog: Value = serde_json::from_str(include_str!(
            "../../../../../json_db/llm_integration_services.json"
        ))
        .map_err(|error| RuntimeError::InvalidRuntimeTable(error.to_string()))?;
        let rows = catalog.get("data").ok_or_else(|| {
            RuntimeError::InvalidRuntimeTable("Catalogue de services source absent".into())
        })?;
        Ok(sqlx::query_scalar::<_, bool>("SELECT public.astral_calculation_admission_ready($1)")
        .bind(rows)
        .fetch_one(&self.pool)
        .await?)
    }

    pub async fn default_reference_version_id(&self) -> Result<i32, RuntimeError> {
        let id = sqlx::query_scalar::<_, i32>(
            r#"
            SELECT id
            FROM astral_reference_versions v
            WHERE status IN ('published', 'draft')
              AND NOT EXISTS (
                  SELECT 1 FROM astral_calculation_profiles p
                  WHERE p.reference_version_id = v.id
              )
            ORDER BY CASE status WHEN 'published' THEN 0 ELSE 1 END, id ASC
            LIMIT 1
            "#,
        )
        .fetch_optional(&self.pool)
        .await?;
        id.ok_or_else(|| {
            RuntimeError::InvalidRuntimeTable("no active astral_reference_versions row".to_string())
        })
    }

    /// Fonction llm_projection_profile.
    pub async fn llm_projection_profile(
        &self,
        contract_version: &str,
        level_code: &str,
    ) -> Result<crate::engine::projection::LlmProjectionProfile, RuntimeError> {
        let row = sqlx::query_as::<_, LlmProjectionProfileRow>(
            r#"
            SELECT id,
                   contract_version,
                   level_code,
                   max_keywords_per_item,
                   max_core_placements,
                   max_supporting_placements,
                   max_dominant_signs,
                   max_dominant_houses,
                   max_dominant_objects,
                   max_house_axes,
                   max_aspects,
                   include_accidental_conditions,
                   include_rulership_details,
                   include_minor_evidence,
                   include_degrees,
                   include_scores
            FROM astral_llm_projection_profiles
            WHERE contract_version = $1
              AND level_code = $2
              AND is_active = true
            "#,
        )
        .bind(contract_version)
        .bind(level_code)
        .fetch_optional(&self.pool)
        .await?;

        row.map(Into::into).ok_or_else(|| {
            RuntimeError::InvalidEngineRequest(format!(
                "unknown llm projection profile: {contract_version}/{level_code}"
            ))
        })
    }

    /// Fonction language_id_for_code.
    pub async fn language_id_for_code(&self, code: &str) -> Result<i32, RuntimeError> {
        Ok(sqlx::query_scalar::<_, i32>(
            r#"
            SELECT id
            FROM languages
            WHERE code = $1
            "#,
        )
        .bind(code)
        .fetch_one(&self.pool)
        .await?)
    }
}

pub(super) async fn read_aspects_for_payload<'e, E>(
    chart_calculation_id: i32,
    executor: E,
) -> Result<Vec<AspectFact>, RuntimeError>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    Ok(sqlx::query_as::<_, PersistedAspectFact>(
        r#"
        SELECT a.source_chart_object_id,
               source.code AS source_object_code,
               source.name AS source_object_name,
               a.target_chart_object_id,
               target.code AS target_object_code,
               target.name AS target_object_name,
               a.aspect_id,
               aspect.code AS aspect_code,
               aspect.name AS aspect_name,
               aspect.family AS aspect_family,
               a.orb_deg::float8 AS orb_deg,
               a.phase_state,
               a.is_applying,
               a.is_exact,
               a.strength_score::float8 AS strength_score,
               primary_valence.name AS primary_valence,
               intensity_modifier.name AS intensity_modifier,
               secondary_effect.name AS secondary_effect,
               COALESCE(
                   primary_valence.interpretive_family,
                   intensity_modifier.interpretive_family,
                   secondary_effect.interpretive_family
               ) AS valence_family,
               COALESCE(
                   primary_valence.is_tonal_valence,
                   intensity_modifier.is_tonal_valence,
                   secondary_effect.is_tonal_valence
               ) AS valence_is_tonal,
               COALESCE(
                   primary_valence.is_intensity_modifier,
                   intensity_modifier.is_intensity_modifier,
                   secondary_effect.is_intensity_modifier
               ) AS valence_is_intensity_modifier,
               a.calculation_notes_json
        FROM astral_calculated_aspects a
        JOIN astral_chart_objects source ON source.id = a.source_chart_object_id
        JOIN astral_chart_objects target ON target.id = a.target_chart_object_id
        JOIN astral_aspects aspect ON aspect.id = a.aspect_id
        LEFT JOIN astral_aspect_profiles profile
          ON profile.aspect_id = aspect.id
         AND profile.reference_version_id = (
             SELECT coalesce(projection_reference_version_id, reference_version_id)
             FROM astral_chart_calculations
             WHERE id = $1
         )
        LEFT JOIN LATERAL (
            SELECT valence.name,
                   valence.interpretive_family,
                   valence.is_tonal_valence,
                   valence.is_intensity_modifier
            FROM astral_aspect_interpretive_effects effect
            JOIN astral_interpretive_valence valence
              ON valence.id = effect.interpretive_valence_id
             AND valence.is_active = true
            WHERE effect.aspect_profile_id = profile.id
              AND effect.reference_version_id = profile.reference_version_id
              AND effect.effect_role = 'primary_valence'
            ORDER BY effect.weight DESC, effect.sort_order, effect.id
            LIMIT 1
        ) primary_valence ON true
        LEFT JOIN LATERAL (
            SELECT valence.name,
                   valence.interpretive_family,
                   valence.is_tonal_valence,
                   valence.is_intensity_modifier
            FROM astral_aspect_interpretive_effects effect
            JOIN astral_interpretive_valence valence
              ON valence.id = effect.interpretive_valence_id
             AND valence.is_active = true
            WHERE effect.aspect_profile_id = profile.id
              AND effect.reference_version_id = profile.reference_version_id
              AND effect.effect_role = 'intensity_modifier'
            ORDER BY effect.weight DESC, effect.sort_order, effect.id
            LIMIT 1
        ) intensity_modifier ON true
        LEFT JOIN LATERAL (
            SELECT valence.name,
                   valence.interpretive_family,
                   valence.is_tonal_valence,
                   valence.is_intensity_modifier
            FROM astral_aspect_interpretive_effects effect
            JOIN astral_interpretive_valence valence
              ON valence.id = effect.interpretive_valence_id
             AND valence.is_active = true
            WHERE effect.aspect_profile_id = profile.id
              AND effect.reference_version_id = profile.reference_version_id
              AND effect.effect_role = 'secondary_effect'
            ORDER BY effect.weight DESC, effect.sort_order, effect.id
            LIMIT 1
        ) secondary_effect ON true
        WHERE a.chart_calculation_id = $1
        ORDER BY a.strength_score DESC NULLS LAST, a.orb_deg, a.id
        "#,
    )
    .bind(chart_calculation_id)
    .fetch_all(executor)
    .await?
    .into_iter()
    .map(Into::into)
    .collect())
}
