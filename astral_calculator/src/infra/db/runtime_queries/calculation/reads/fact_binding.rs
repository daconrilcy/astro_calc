use super::*;

impl RuntimeQueries {
    pub async fn candidate_fact_reference(
        tx: &mut Transaction<'_, Postgres>,
        reference_version_id: i32,
    ) -> Result<i32, RuntimeError> {
        let binding = sqlx::query_scalar::<_, i32>(
            r#"SELECT r.projection_reference_version_id
               FROM astral_calculation_projection_references r
               JOIN astral_reference_versions c ON c.id = r.calculation_reference_version_id
               WHERE c.id = $1 AND c.is_locked AND c.status = 'published'
                 AND astral_calculation_publication_valid(c.id)
                 AND (
                     SELECT count(*) = 14 AND bool_and(
                         (r.projection_catalog_snapshot_json -> actual.name) IS NOT DISTINCT FROM actual.rows)
                     FROM (
                         SELECT name, jsonb_agg(data ORDER BY data::text) AS rows
                         FROM (
                             SELECT 'astral_house_systems' AS name, to_jsonb(t) - ARRAY['created_at','updated_at'] AS data FROM astral_house_systems t
                             UNION ALL SELECT 'astral_coordinate_reference_systems', to_jsonb(t) - ARRAY['created_at','updated_at'] FROM astral_coordinate_reference_systems t
                             UNION ALL SELECT 'astral_zodiacal_reference_systems', to_jsonb(t) - ARRAY['created_at','updated_at'] FROM astral_zodiacal_reference_systems t
                             UNION ALL SELECT 'astral_lunar_phase_definitions', to_jsonb(t) - ARRAY['created_at','updated_at'] FROM astral_lunar_phase_definitions t
                             UNION ALL SELECT 'astral_object_motion_states', to_jsonb(t) - ARRAY['created_at','updated_at'] FROM astral_object_motion_states t
                             UNION ALL SELECT 'astral_horizon_positions', to_jsonb(t) - ARRAY['created_at','updated_at'] FROM astral_horizon_positions t
                             UNION ALL SELECT 'astral_accidental_dignity_score_weights', to_jsonb(t) - ARRAY['created_at','updated_at'] FROM astral_accidental_dignity_score_weights t
                             UNION ALL SELECT 'astral_accidental_overall_polarity_bands', to_jsonb(t) - ARRAY['created_at','updated_at'] FROM astral_accidental_overall_polarity_bands t
                             UNION ALL SELECT 'astral_essential_dignity_score_weights', to_jsonb(t) - ARRAY['created_at','updated_at'] FROM astral_essential_dignity_score_weights t
                             UNION ALL SELECT 'astral_aspect_families', to_jsonb(t) - ARRAY['created_at','updated_at'] FROM astral_aspect_families t
                             UNION ALL SELECT 'astral_basic_product_scoring_profiles', to_jsonb(t) - ARRAY['created_at','updated_at'] FROM astral_basic_product_scoring_profiles t
                             UNION ALL SELECT 'astral_dignity_functional_effects', to_jsonb(t) - ARRAY['created_at','updated_at'] FROM astral_dignity_functional_effects t
                             UNION ALL SELECT 'astral_accidental_condition_triggers', to_jsonb(t) - ARRAY['created_at','updated_at'] FROM astral_accidental_condition_triggers t
                             UNION ALL SELECT 'astral_accidental_scoring_params', to_jsonb(t) - ARRAY['created_at','updated_at'] FROM astral_accidental_scoring_params t
                         ) AS entries GROUP BY name
                     ) AS actual
                 )"#,
        )
        .bind(reference_version_id)
        .fetch_optional(&mut **tx)
        .await?;
        binding.ok_or_else(|| invalid_candidate("missing or unpublished projection binding"))
    }
}
