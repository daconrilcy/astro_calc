use super::*;

const TABLES: &[(&str, &str)] = &[
    ("astral_chart_objects", "id int, code text, name text, swe_id int, is_active bool, is_calculable bool, sort_order int"),
    ("astral_chart_object_definitions", "chart_object_id int, astrological_role_id int, is_luminary bool, is_planet_symbolic bool, is_visible_to_naked_eye bool"),
    ("astral_astrological_roles", "id int, code text, label text"),
    ("astral_chart_object_signal_profiles", "chart_object_id int, position_priority_base float8, angle_priority_base float8, source_weight float8"),
    ("astral_object_nature_assignments", "chart_object_id int, nature_type_id int, is_primary bool"),
    ("astral_object_nature_types", "id int, code text, sort_order int"),
    ("astral_signs", "id int, code text, name text"),
    ("astral_sign_profiles", "astral_sign_id int, astral_element_id int, astral_modality_id int, astral_polarity_id int"),
    ("astral_elements", "id int, code text, label text"),
    ("astral_modalities", "id int, code text, name text"),
    ("astral_polarities", "id int, code text, name text"),
    ("astral_sign_keywords", "astral_sign_id int, keywords_json jsonb, shadow_keywords_json jsonb"),
    ("astral_houses", "id int, number int, name text, theme_code text, house_modality_id int"),
    ("astral_house_modalities", "id int, name text, label text, accidental_strength text, priority_delta float8, interpretation_weight text"),
    ("astral_house_axis_definitions", "id int, key text, title text, summary text"),
    ("astral_house_axis_members", "axis_id int, house_id int, opposite_house_id int"),
    ("astral_object_sect_affinities", "object_code text, sect_affinity_code text, is_variable bool, description text, is_active bool, sort_order int, id int"),
];

fn with_snapshot(query: &str) -> String {
    let tables = TABLES.iter().map(|(name, columns)| {
        format!("{name} AS (SELECT * FROM jsonb_to_recordset($1::jsonb -> '{name}') AS t({columns}))")
    }).collect::<Vec<_>>().join(", ");
    format!("WITH {tables} {query}")
}

pub(crate) struct CandidateMetadataRows {
    pub objects: Vec<ChartObject>,
    pub signs: Vec<SignReference>,
    pub houses: Vec<HouseReference>,
    pub house_axes: Vec<HouseAxisReferenceRow>,
    pub sect_affinities: Vec<ObjectSectAffinityReferenceRow>,
}

impl RuntimeQueries {
    pub(crate) async fn candidate_binding(
        &self,
        version: i32,
    ) -> Result<Option<i32>, RuntimeError> {
        let binding = sqlx::query_as::<_, (String, bool, Option<i32>)>(
            "SELECT v.status, v.is_locked, r.projection_reference_version_id FROM astral_reference_versions v
             LEFT JOIN astral_calculation_projection_references r ON r.calculation_reference_version_id = v.id
             WHERE v.id = $1"
        ).bind(version).fetch_optional(&self.pool).await?;
        match binding {
            Some((status, true, Some(id))) if status == "published" => Ok(Some(id)),
            Some((status, _, _)) if status == "published" => Err(
                RuntimeError::InvalidRuntimeTable("missing published projection binding".into()),
            ),
            Some(_) => Ok(None),
            None => Err(RuntimeError::InvalidRuntimeTable(
                "unknown reference version".into(),
            )),
        }
    }

    pub(crate) async fn candidate_metadata_rows(
        &self,
        calculation: i32,
        projection: i32,
    ) -> Result<CandidateMetadataRows, RuntimeError> {
        let snapshot = sqlx::query_scalar::<_, serde_json::Value>(
            "SELECT r.projection_catalog_snapshot_json
             FROM astral_calculation_projection_references r
             JOIN astral_reference_versions v ON v.id = r.calculation_reference_version_id
             WHERE v.id = $1 AND v.is_locked AND v.status = 'published'
               AND r.projection_reference_version_id = $2",
        )
        .bind(calculation)
        .bind(projection)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| {
            RuntimeError::InvalidRuntimeTable("invalid candidate metadata binding".into())
        })?;
        let objects = sqlx::query_as::<_, ChartObject>(&with_snapshot(
            r#"
            SELECT o.id, o.code, o.name, o.swe_id, role.code AS role_code,
                   role.label AS role_label, def.is_luminary, def.is_planet_symbolic,
                   def.is_visible_to_naked_eye,
                   (SELECT jsonb_agg(nt.code ORDER BY nt.sort_order, nt.id)
                    FROM astral_object_nature_assignments na
                    JOIN astral_object_nature_types nt ON nt.id = na.nature_type_id
                    WHERE na.chart_object_id = o.id AND na.is_primary) AS nature_codes,
                   sp.position_priority_base, sp.angle_priority_base, sp.source_weight
            FROM astral_chart_objects o
            LEFT JOIN astral_chart_object_definitions def ON def.chart_object_id = o.id
            LEFT JOIN astral_astrological_roles role ON role.id = def.astrological_role_id
            LEFT JOIN astral_chart_object_signal_profiles sp ON sp.chart_object_id = o.id
            WHERE o.is_active AND o.is_calculable ORDER BY o.sort_order, o.id
        "#,
        ))
        .bind(&snapshot)
        .fetch_all(&self.pool)
        .await?;
        let signs = sqlx::query_as::<_, SignReference>(&with_snapshot(
            r#"
            SELECT s.id, s.code, s.name, e.code AS element_code, e.label AS element_label,
                   m.code AS modality_code, m.name AS modality_name,
                   p.code AS polarity_code, p.name AS polarity_name,
                   k.keywords_json, k.shadow_keywords_json
            FROM astral_signs s
            LEFT JOIN astral_sign_profiles sp ON sp.astral_sign_id = s.id
            LEFT JOIN astral_elements e ON e.id = sp.astral_element_id
            LEFT JOIN astral_modalities m ON m.id = sp.astral_modality_id
            LEFT JOIN astral_polarities p ON p.id = sp.astral_polarity_id
            LEFT JOIN astral_sign_keywords k ON k.astral_sign_id = s.id
            ORDER BY s.id
        "#,
        ))
        .bind(&snapshot)
        .fetch_all(&self.pool)
        .await?;
        let houses = sqlx::query_as::<_, HouseReference>(&with_snapshot(
            r#"
            SELECT h.id, h.number, h.name, h.theme_code, m.name AS modality_code,
                   m.label AS modality_label, m.accidental_strength,
                   m.priority_delta AS modality_priority_delta, m.interpretation_weight
            FROM astral_houses h LEFT JOIN astral_house_modalities m ON m.id = h.house_modality_id
            ORDER BY h.number
        "#,
        ))
        .bind(&snapshot)
        .fetch_all(&self.pool)
        .await?;
        let sect_affinities = sqlx::query_as::<_, ObjectSectAffinityReferenceRow>(&with_snapshot(
            r#"
            SELECT object_code, sect_affinity_code, is_variable, description
            FROM astral_object_sect_affinities WHERE is_active ORDER BY sort_order, id
        "#,
        ))
        .bind(&snapshot)
        .fetch_all(&self.pool)
        .await?;
        let house_axes = sqlx::query_as::<_, HouseAxisReferenceRow>(&with_snapshot(
            r#"
            SELECT a.key AS axis_code, ha.number AS house_a_number,
                   hb.number AS house_b_number, ha.theme_code AS theme_a_code,
                   hb.theme_code AS theme_b_code, a.title AS label, a.summary AS description
            FROM astral_house_axis_definitions a
            JOIN astral_house_axis_members m ON m.axis_id = a.id
            JOIN astral_houses ha ON ha.id = m.house_id
            JOIN astral_houses hb ON hb.id = m.opposite_house_id
            WHERE ha.number < hb.number ORDER BY ha.number
        "#,
        ))
        .bind(&snapshot)
        .fetch_all(&self.pool)
        .await?;
        Ok(CandidateMetadataRows {
            objects,
            signs,
            houses,
            house_axes,
            sect_affinities,
        })
    }
}
