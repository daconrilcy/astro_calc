mod fact_binding;

use super::super::*;
use std::collections::{HashMap, HashSet};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::application::ports::{
    CalculationStatus, CandidateFactIdentity, CandidateFactProvenance, StoredCandidateChart,
    CANDIDATE_FACT_VERSION,
};
use crate::infra::db::models::{CandidateChartRow, CandidateCuspRow, CandidateSnapshotRow};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FactEnvelope<T> {
    ordinal: usize,
    fact: T,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredProvenance {
    pub provenance: CandidateFactProvenance,
    pub counts: Option<FactCounts>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FactCounts {
    pub positions: usize,
    pub house_cusps: usize,
    pub aspects: usize,
}

impl From<&CalculatedChartFacts> for FactCounts {
    fn from(facts: &CalculatedChartFacts) -> Self {
        Self {
            positions: facts.positions.len(),
            house_cusps: facts.house_cusps.len(),
            aspects: facts.aspects.len(),
        }
    }
}

fn invalid_candidate(message: &str) -> RuntimeError {
    RuntimeError::InvalidRuntimeTable(format!("candidate chart: {message}"))
}

pub(super) fn validate_candidate_facts(facts: &CalculatedChartFacts) -> Result<(), RuntimeError> {
    if facts.house_cusps.len() != 12
        || facts
            .house_cusps
            .iter()
            .enumerate()
            .any(|(i, cusp)| cusp.house_number != i as i32 + 1 || !cusp.longitude_deg.is_finite())
    {
        return Err(invalid_candidate("twelve ordered cusps required"));
    }
    let positions: HashSet<_> = facts
        .positions
        .iter()
        .map(|p| {
            (
                p.chart_object_id,
                p.zodiacal_reference_system_id,
                p.coordinate_reference_system_id,
            )
        })
        .collect();
    if positions.is_empty() || positions.len() != facts.positions.len() {
        return Err(invalid_candidate("missing or duplicate positions"));
    }
    let objects: HashSet<_> = facts.positions.iter().map(|p| p.chart_object_id).collect();
    let mut aspects = HashSet::new();
    for aspect in &facts.aspects {
        if !objects.contains(&aspect.source_chart_object_id)
            || !objects.contains(&aspect.target_chart_object_id)
            || !aspects.insert((
                aspect.source_chart_object_id,
                aspect.target_chart_object_id,
                aspect.aspect_id,
            ))
        {
            return Err(invalid_candidate("orphan or duplicate aspect"));
        }
    }
    Ok(())
}

pub(super) fn validate_provenance(
    provenance: &CandidateFactProvenance,
) -> Result<(), RuntimeError> {
    if provenance.time_model.trim().is_empty()
        || provenance.tzdb_version.trim().is_empty()
        || !provenance.jd_tt.is_finite()
        || !provenance.jd_ut1.is_finite()
        || provenance.sources.is_empty()
        || provenance.sources.iter().any(|s| {
            s.file_name.is_empty()
                || s.file_name.contains(['/', '\\'])
                || s.content_sha256.len() != 64
                || !s.content_sha256.bytes().all(|b| b.is_ascii_hexdigit())
                || !s.coverage_tt.0.is_finite()
                || !s.coverage_tt.1.is_finite()
                || s.coverage_tt.0 >= s.coverage_tt.1
                || provenance.jd_tt < s.coverage_tt.0
                || provenance.jd_tt > s.coverage_tt.1
        })
    {
        return Err(invalid_candidate("invalid source or time provenance"));
    }
    Ok(())
}

fn decode_snapshots<T: DeserializeOwned>(
    rows: Vec<CandidateSnapshotRow>,
) -> Result<Vec<T>, RuntimeError> {
    rows.into_iter()
        .enumerate()
        .map(|(ordinal, row)| {
            if !row.matches_columns {
                return Err(invalid_candidate("snapshot differs from stored columns"));
            }
            let value = row
                .fact_snapshot_json
                .ok_or_else(|| invalid_candidate("missing fact snapshot"))?;
            let envelope: FactEnvelope<T> = serde_json::from_value(value)?;
            if envelope.ordinal != ordinal {
                return Err(invalid_candidate("non-contiguous fact ordinals"));
            }
            Ok(envelope.fact)
        })
        .collect()
}

impl RuntimeQueries {
    pub async fn candidate_projection_reference(
        tx: &mut Transaction<'_, Postgres>,
        reference_version_id: i32,
    ) -> Result<i32, RuntimeError> {
        let binding = sqlx::query_scalar::<_, i32>(
            r#"
            SELECT r.projection_reference_version_id
            FROM astral_calculation_projection_references r
            JOIN astral_reference_versions v ON v.id = r.calculation_reference_version_id
            WHERE r.calculation_reference_version_id = $1 AND v.is_locked AND v.status = 'published'
              AND astral_projection_catalog_complete(r.projection_reference_version_id)
              AND r.projection_catalog_snapshot_json =
                  astral_projection_catalog_snapshot(r.projection_reference_version_id)
            "#,
        )
        .bind(reference_version_id)
        .fetch_optional(&mut **tx)
        .await?;
        binding.ok_or_else(|| invalid_candidate("missing or changed projection binding"))
    }

    pub async fn read_candidate_in_tx(
        tx: &mut Transaction<'_, Postgres>,
        id: i32,
    ) -> Result<Option<StoredCandidateChart>, RuntimeError> {
        let row = sqlx::query_as::<_, CandidateChartRow>(
            r#"
            SELECT c.id, c.status, c.input_data_json, c.input_hash, c.idempotency_key,
                   c.engine_version, c.ephemeris_version, c.stale_after_seconds,
                   c.reference_version_id, c.calculation_profile_version_id,
                   c.projection_reference_version_id, c.fact_provenance_json, p.code AS profile_code
            FROM astral_chart_calculations c
            JOIN astral_calculation_profiles p ON p.id = c.calculation_profile_version_id
                AND p.reference_version_id = c.reference_version_id
            WHERE c.id = $1 AND c.chart_type = 'natal' AND c.fact_version = $2
            FOR UPDATE OF c
            "#,
        )
        .bind(id)
        .bind(CANDIDATE_FACT_VERSION)
        .fetch_optional(&mut **tx)
        .await?;
        let Some(row) = row else { return Ok(None) };
        let projection = Self::candidate_fact_reference(tx, row.reference_version_id).await?;
        let stored: StoredProvenance = serde_json::from_value(row.fact_provenance_json)?;
        let provenance = stored.provenance;
        validate_provenance(&provenance)?;
        let input: NatalChartInput = serde_json::from_value(row.input_data_json)?;
        if projection != row.projection_reference_version_id
            || provenance.astrology_profile.code() != row.profile_code
            || input.reference_version_id != row.reference_version_id
        {
            return Err(invalid_candidate("identity mismatch"));
        }
        let options = RuntimeOptions {
            engine_version: row
                .engine_version
                .ok_or_else(|| invalid_candidate("missing engine version"))?,
            ephemeris_version: row
                .ephemeris_version
                .ok_or_else(|| invalid_candidate("missing ephemeris version"))?,
            stale_after_seconds: row
                .stale_after_seconds
                .ok_or_else(|| invalid_candidate("missing stale threshold"))?,
        };
        let facts = read_candidate_facts(tx, id).await?;
        let counts = stored
            .counts
            .ok_or_else(|| invalid_candidate("missing fact counts"))?;
        if counts.positions != facts.positions.len()
            || counts.house_cusps != facts.house_cusps.len()
            || counts.aspects != facts.aspects.len()
        {
            return Err(invalid_candidate("incomplete fact set"));
        }
        Ok(Some(StoredCandidateChart {
            id: row.id,
            status: CalculationStatus::from_db_str(&row.status),
            input,
            input_hash: row.input_hash,
            idempotency_key: row.idempotency_key,
            options,
            identity: CandidateFactIdentity {
                calculation_profile_version_id: row.calculation_profile_version_id,
                projection_reference_version_id: projection,
                provenance,
            },
            facts,
        }))
    }

    pub async fn projection_aspects_in_tx(
        tx: &mut Transaction<'_, Postgres>,
        id: i32,
    ) -> Result<Vec<AspectFact>, RuntimeError> {
        let chart = Self::read_candidate_in_tx(tx, id)
            .await?
            .ok_or_else(|| invalid_candidate("candidate chart not found"))?;
        Self::candidate_projection_reference(tx, chart.input.reference_version_id).await?;
        let labels = super::super::projection::read_aspects_for_payload(id, &mut **tx).await?;
        let labels: HashMap<_, _> = labels
            .into_iter()
            .map(|a| {
                (
                    (
                        a.source_chart_object_id,
                        a.target_chart_object_id,
                        a.aspect_id,
                    ),
                    a,
                )
            })
            .collect();
        chart
            .facts
            .aspects
            .into_iter()
            .map(|mut fact| {
                let key = (
                    fact.source_chart_object_id,
                    fact.target_chart_object_id,
                    fact.aspect_id,
                );
                let label = labels
                    .get(&key)
                    .ok_or_else(|| invalid_candidate("missing projection aspect"))?;
                fact.primary_valence = label.primary_valence.clone();
                fact.intensity_modifier = label.intensity_modifier.clone();
                fact.secondary_effect = label.secondary_effect.clone();
                fact.valence_family = label.valence_family.clone();
                fact.valence_is_tonal = label.valence_is_tonal;
                fact.valence_is_intensity_modifier = label.valence_is_intensity_modifier;
                Ok(fact)
            })
            .collect()
    }

    pub async fn candidate_payload_in_tx(
        tx: &mut Transaction<'_, Postgres>,
        id: i32,
        product: &str,
        language: Option<i32>,
    ) -> Result<Option<BasicPayload>, RuntimeError> {
        let value = sqlx::query_as::<_, (Value, i32, i32, i32, String)>(
            r#"SELECT p.payload_json, p.reference_version_id, c.projection_reference_version_id,
                      c.reference_version_id, c.status
               FROM astral_interpretation_generation_payloads p
               JOIN astral_chart_calculations c ON c.id = p.chart_calculation_id
               WHERE p.chart_calculation_id = $1 AND p.product_code = $2
                 AND p.language_id IS NOT DISTINCT FROM $3 AND c.fact_version = $4"#,
        )
        .bind(id)
        .bind(product)
        .bind(language)
        .bind(CANDIDATE_FACT_VERSION)
        .fetch_optional(&mut **tx)
        .await?;
        let Some((value, reference, projection, calculation, status)) = value else {
            return Ok(None);
        };
        Self::candidate_projection_reference(tx, calculation).await?;
        let payload: BasicPayload = serde_json::from_value(value)?;
        if status != "completed"
            || reference != projection
            || payload.chart_calculation_id != id
            || payload.reference_version_id != calculation
            || payload.product_code != product
        {
            return Err(invalid_candidate("payload identity mismatch"));
        }
        Ok(Some(payload))
    }
}

async fn read_candidate_facts(
    tx: &mut Transaction<'_, Postgres>,
    id: i32,
) -> Result<CalculatedChartFacts, RuntimeError> {
    let positions = sqlx::query_as::<_, CandidateSnapshotRow>(
        r#"SELECT fact_snapshot_json,
                  (fact_snapshot_json->'fact'->'facts_json') IS NOT DISTINCT FROM
                      coalesce(facts_json, 'null'::jsonb) AS matches_columns
           FROM astral_calculated_chart_object_positions
           WHERE chart_calculation_id = $1
           ORDER BY (fact_snapshot_json->>'ordinal')::bigint NULLS LAST"#,
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    let aspects = sqlx::query_as::<_, CandidateSnapshotRow>(
        r#"SELECT fact_snapshot_json,
                  (fact_snapshot_json->'fact'->'calculation_notes_json') IS NOT DISTINCT FROM
                      coalesce(calculation_notes_json, 'null'::jsonb) AS matches_columns
           FROM astral_calculated_aspects
           WHERE chart_calculation_id = $1
           ORDER BY (fact_snapshot_json->>'ordinal')::bigint NULLS LAST"#,
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    let cusps = sqlx::query_as::<_, CandidateCuspRow>(
        r#"SELECT c.house_id, h.number AS house_number, c.sign_id,
                  c.longitude_deg::float8 AS longitude_deg
           FROM astral_calculated_house_cusps c JOIN astral_houses h ON h.id = c.house_id
           WHERE c.chart_calculation_id = $1 ORDER BY h.number"#,
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    let facts = CalculatedChartFacts {
        positions: decode_snapshots(positions)?,
        aspects: decode_snapshots(aspects)?,
        house_cusps: cusps
            .into_iter()
            .map(|c| HouseCuspFact {
                house_id: c.house_id,
                house_number: c.house_number,
                sign_id: c.sign_id,
                longitude_deg: c.longitude_deg,
            })
            .collect(),
    };
    validate_candidate_facts(&facts)?;
    Ok(facts)
}

const STATUS_COMPLETED: &str = "completed";

impl RuntimeQueries {
    pub async fn existing_basic_payload(
        &self,
        chart_calculation_id: i32,
        product_code: &str,
        language_id: Option<i32>,
    ) -> Result<Option<BasicPayload>, RuntimeError> {
        let row = sqlx::query_scalar::<_, Value>(
            r#"
            SELECT p.payload_json
            FROM astral_interpretation_generation_payloads p
            JOIN astral_chart_calculations c ON c.id = p.chart_calculation_id
            WHERE p.chart_calculation_id = $1 AND c.fact_version IS NULL
              AND p.product_code IS NOT DISTINCT FROM $2
              AND p.language_id IS NOT DISTINCT FROM $3
            "#,
        )
        .bind(chart_calculation_id)
        .bind(product_code)
        .bind(language_id)
        .fetch_optional(&self.pool)
        .await?;

        row.map(parse_existing_basic_payload_value)
            .transpose()
            .map(Option::flatten)
    }

    pub async fn positions_for_payload(
        &self,
        chart_calculation_id: i32,
    ) -> Result<Vec<ObjectPositionFact>, RuntimeError> {
        Ok(sqlx::query_as::<_, PersistedObjectPositionFact>(
            r#"
            SELECT p.chart_object_id,
                   o.code AS object_code,
                   o.name AS object_name,
                   p.zodiacal_reference_system_id,
                   p.coordinate_reference_system_id,
                   p.sign_id,
                   s.code AS sign_code,
                   s.name AS sign_name,
                   p.house_id,
                   h.number AS house_number,
                   h.name AS house_name,
                   p.motion_state_id,
                   p.horizon_position_id,
                   p.longitude_deg::float8 AS longitude_deg,
                   p.latitude_deg::float8 AS latitude_deg,
                   p.apparent_speed_deg_per_day::float8 AS apparent_speed_deg_per_day,
                   p.altitude_deg::float8 AS altitude_deg,
                   p.is_visible,
                   COALESCE(p.facts_json, '{}'::jsonb)
                   || jsonb_build_object(
                       'sign_context', jsonb_strip_nulls(jsonb_build_object(
                           'element', element.code,
                           'element_label', element.label,
                           'modality', sign_modality.code,
                           'modality_label', sign_modality.name,
                           'polarity', polarity.code,
                           'polarity_label', polarity.name,
                           'keywords', sign_keywords.keywords_json
                       )),
                       'house_modality', CASE
                           WHEN house_modality.id IS NULL THEN NULL
                           ELSE jsonb_strip_nulls(jsonb_build_object(
                               'code', house_modality.name,
                               'label', house_modality.label,
                               'accidental_strength', house_modality.accidental_strength,
                               'priority_delta', house_modality.priority_delta,
                               'interpretation_weight', house_modality.interpretation_weight
                           ))
                       END,
                       'house_context', CASE
                           WHEN h.id IS NULL THEN NULL
                           ELSE jsonb_strip_nulls(jsonb_build_object(
                               'theme_code', h.theme_code
                           ))
                       END,
                       'object_context', jsonb_strip_nulls(jsonb_build_object(
                           'role', role.code,
                           'role_label', role.label,
                           'nature', (
                               SELECT jsonb_agg(nt.code ORDER BY nt.sort_order, nt.id)
                               FROM astral_object_nature_assignments na
                               JOIN astral_object_nature_types nt ON nt.id = na.nature_type_id
                               WHERE na.chart_object_id = o.id
                                 AND na.is_primary = true
                           ),
                           'is_luminary', object_definition.is_luminary,
                           'is_planet_symbolic', object_definition.is_planet_symbolic,
                           'is_visible_to_naked_eye', object_definition.is_visible_to_naked_eye,
                           'signal_scoring', CASE
                               WHEN signal_profile.id IS NULL THEN NULL
                               ELSE jsonb_strip_nulls(jsonb_build_object(
                                   'position_priority_base', signal_profile.position_priority_base,
                                   'angle_priority_base', signal_profile.angle_priority_base,
                                   'source_weight', signal_profile.source_weight
                               ))
                           END
                       )),
                       'motion_context', CASE
                           WHEN motion.id IS NULL THEN NULL
                           ELSE jsonb_strip_nulls(jsonb_build_object(
                               'motion_state', motion.code,
                               'label', motion.label,
                               'motion_family', motion.motion_family
                           ))
                       END
                   ) AS facts_json
            FROM astral_calculated_chart_object_positions p
            JOIN astral_chart_calculations c ON c.id = p.chart_calculation_id
            JOIN astral_chart_objects o ON o.id = p.chart_object_id
            JOIN astral_signs s ON s.id = p.sign_id
            LEFT JOIN astral_sign_profiles sign_profile ON sign_profile.astral_sign_id = s.id
            LEFT JOIN astral_elements element ON element.id = sign_profile.astral_element_id
            LEFT JOIN astral_modalities sign_modality ON sign_modality.id = sign_profile.astral_modality_id
            LEFT JOIN astral_polarities polarity ON polarity.id = sign_profile.astral_polarity_id
            LEFT JOIN astral_sign_keywords sign_keywords ON sign_keywords.astral_sign_id = s.id
            LEFT JOIN astral_houses h ON h.id = p.house_id
            LEFT JOIN astral_house_modalities house_modality ON house_modality.id = h.house_modality_id
            LEFT JOIN astral_chart_object_definitions object_definition ON object_definition.chart_object_id = o.id
            LEFT JOIN astral_astrological_roles role ON role.id = object_definition.astrological_role_id
            LEFT JOIN astral_chart_object_signal_profiles signal_profile
              ON signal_profile.chart_object_id = o.id
             AND signal_profile.reference_version_id = c.reference_version_id
            LEFT JOIN astral_object_motion_states motion ON motion.id = p.motion_state_id
            WHERE p.chart_calculation_id = $1 AND c.fact_version IS NULL
            ORDER BY o.sort_order, o.id
            "#,
        )
        .bind(chart_calculation_id)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
    }

    pub async fn natal_input_for_calculation(
        &self,
        chart_calculation_id: i32,
    ) -> Result<NatalChartInput, RuntimeError> {
        let row = sqlx::query_scalar::<_, serde_json::Value>(
            r#"
            SELECT input_data_json
            FROM astral_chart_calculations
            WHERE id = $1
              AND chart_type = 'natal'
              AND status = $2
              AND fact_version IS NULL
            "#,
        )
        .bind(chart_calculation_id)
        .bind(STATUS_COMPLETED)
        .fetch_optional(&self.pool)
        .await?;
        let Some(value) = row else {
            return Err(RuntimeError::InvalidEngineRequest(
                "completed natal calculation input not found".to_string(),
            ));
        };
        Ok(serde_json::from_value(value)?)
    }

    pub async fn aspects_for_payload(
        &self,
        chart_calculation_id: i32,
    ) -> Result<Vec<AspectFact>, RuntimeError> {
        let legacy: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM astral_chart_calculations WHERE id = $1 AND fact_version IS NULL)",
        ).bind(chart_calculation_id).fetch_one(&self.pool).await?;
        if !legacy {
            return Err(invalid_candidate("legacy chart required"));
        }
        super::super::projection::read_aspects_for_payload(chart_calculation_id, &self.pool).await
    }

    pub async fn aspects_for_payload_in_tx(
        tx: &mut Transaction<'_, Postgres>,
        chart_calculation_id: i32,
    ) -> Result<Vec<AspectFact>, RuntimeError> {
        let legacy: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM astral_chart_calculations WHERE id = $1 AND fact_version IS NULL)",
        ).bind(chart_calculation_id).fetch_one(&mut **tx).await?;
        if !legacy {
            return Err(invalid_candidate("legacy chart required"));
        }
        super::super::projection::read_aspects_for_payload(chart_calculation_id, &mut **tx).await
    }
}
