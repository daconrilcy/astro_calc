use super::*;

#[async_trait]
impl NatalReferenceStore for ReferenceRepository {
    async fn candidate_reference_metadata(
        &self,
        calculation: i32,
        projection: i32,
    ) -> Result<crate::application::ports::CandidateReferenceMetadata, RuntimeError> {
        let rows = self
            .inner
            .candidate_metadata_rows(calculation, projection)
            .await?;
        Ok(crate::application::ports::CandidateReferenceMetadata {
            objects: rows.objects.into_iter().map(map_chart_object).collect(),
            signs: rows.signs.into_iter().map(map_sign_reference).collect(),
            houses: rows.houses.into_iter().map(map_house_reference).collect(),
            house_axes: rows.house_axes.into_iter().map(Into::into).collect(),
            sect_affinities: rows.sect_affinities.into_iter().map(Into::into).collect(),
        })
    }

    async fn active_chart_objects(
        &self,
        reference_version_id: i32,
    ) -> Result<Vec<ChartObject>, RuntimeError> {
        ReferenceRepository::active_chart_objects(self, reference_version_id).await
    }

    async fn aspect_definitions(&self) -> Result<Vec<AspectDefinition>, RuntimeError> {
        ReferenceRepository::aspect_definitions(self).await
    }

    async fn major_aspect_family_reference(
        &self,
    ) -> Result<AppMajorAspectFamilyReference, RuntimeError> {
        ReferenceRepository::major_aspect_family_reference(self)
            .await
            .map(|row| AppMajorAspectFamilyReference {
                expected_aspect_count: row.expected_aspect_count,
                max_default_orb_deg: row.max_default_orb_deg,
            })
    }

    async fn domicile_ruler_references(
        &self,
        reference_version_id: i32,
    ) -> Result<Vec<DomicileRulerReference>, RuntimeError> {
        ReferenceRepository::domicile_ruler_references(self, reference_version_id).await
    }

    async fn house_axis_references(
        &self,
    ) -> Result<Vec<crate::domain::HouseAxisReference>, RuntimeError> {
        ReferenceRepository::house_axis_references(self).await
    }

    async fn lunar_phase_references(
        &self,
    ) -> Result<Vec<crate::domain::LunarPhaseReference>, RuntimeError> {
        ReferenceRepository::lunar_phase_references(self).await
    }

    async fn accidental_dignity_condition_references(
        &self,
    ) -> Result<Vec<crate::domain::AccidentalDignityConditionReference>, RuntimeError> {
        ReferenceRepository::accidental_dignity_condition_references(self).await
    }

    async fn object_sect_affinity_references(
        &self,
    ) -> Result<Vec<crate::domain::ObjectSectAffinityReference>, RuntimeError> {
        ReferenceRepository::object_sect_affinity_references(self).await
    }
}
