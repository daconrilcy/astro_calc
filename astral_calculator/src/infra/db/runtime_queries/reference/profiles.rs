use crate::domain::CalculationProfileSnapshot;
use crate::infra::db::runtime_queries::RuntimeQueries;
use crate::shared::error::RuntimeError;

impl RuntimeQueries {
    pub(crate) async fn calculation_profile(
        &self,
        version_id: i32,
        code: &str,
    ) -> Result<CalculationProfileSnapshot, RuntimeError> {
        let value = sqlx::query_scalar::<_, serde_json::Value>(
            r#"
            SELECT jsonb_build_object(
                'profile', to_jsonb(p), 'version', v.version,
                'aspects', coalesce((
                    SELECT jsonb_agg(jsonb_build_object(
                        'aspect_id', a.id, 'definition_id', d.id, 'code', a.code, 'angle', a.angle,
                        'default_orb_deg', d.default_orb_deg,
                        'intensity_thresholds', pa.intensity_thresholds))
                    FROM astral_calculation_profile_aspects pa
                    JOIN astral_aspects a ON a.id = pa.aspect_id
                    JOIN astral_aspect_definitions d ON d.aspect_id = a.id
                      AND d.reference_version_id = p.reference_version_id
                      AND d.astral_system_id = p.astral_system_id
                      AND d.is_enabled AND d.is_major
                    WHERE pa.profile_id = p.id
                ), '[]'::jsonb),
                'rules', coalesce((
                    SELECT jsonb_agg(jsonb_build_object(
                        'id', r.id, 'aspect_id', r.aspect_id,
                        'calculation_context', r.calculation_context,
                        'priority', r.priority, 'orb_deg', r.orb_deg,
                        'source', jsonb_build_object(
                            'body_type', r.source_body_type,
                            'chart_object_id', r.source_chart_object_id,
                            'astral_point_id', r.source_astral_point_id,
                            'angle_point_id', r.source_angle_point_id),
                        'target', jsonb_build_object(
                            'body_type', r.target_body_type,
                            'chart_object_id', r.target_chart_object_id,
                            'astral_point_id', r.target_astral_point_id,
                            'angle_point_id', r.target_angle_point_id)))
                    FROM astral_aspect_orb_rules r
                    JOIN astral_calculation_profile_aspects pa
                      ON pa.profile_id = p.id AND pa.aspect_id = r.aspect_id
                    WHERE r.reference_version_id = p.reference_version_id
                      AND r.astral_system_id = p.astral_system_id AND r.is_enabled
                ), '[]'::jsonb),
                'signs', (SELECT jsonb_agg(jsonb_build_object('id', id, 'code', code))
                          FROM astral_signs),
                'domiciles', coalesce((
                    SELECT jsonb_agg(jsonb_build_object('sign_id', d.astral_sign_id,
                        'chart_object_id', d.chart_object_id, 'weight', d.weight))
                    FROM astral_object_sign_dignities d
                    JOIN astral_dignity_type dt ON dt.id = d.astral_dignity_type_id
                    WHERE d.reference_version_id = p.reference_version_id
                      AND d.astral_system_id = p.astral_system_id
                      AND dt.code = 'domicile' AND d.is_primary
                ), '[]'::jsonb),
                'angle_objects', (SELECT jsonb_object_agg(a.id, o.id)
                    FROM astral_angle_points a CROSS JOIN astral_chart_objects o
                    WHERE p.body_types ? o.id::text
                      AND astral_calculation_endpoint_matches(p.body_types, o.id, 'angle', NULL, NULL, a.id))
            )
            FROM astral_calculation_profiles p
            JOIN astral_reference_versions v ON v.id = p.reference_version_id
            WHERE v.id = $1 AND p.code = $2 AND v.status = 'published'
              AND v.is_locked AND astral_calculation_publication_valid(v.id)
            "#,
        )
        .bind(version_id)
        .bind(code)
        .fetch_optional(self.pool())
        .await?
        .ok_or_else(|| RuntimeError::InvalidRuntimeTable(
            format!("published calculation profile {code} at version {version_id} unavailable")
        ))?;
        Ok(serde_json::from_value(value)?)
    }
}
