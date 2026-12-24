use crate::application::ports::{
    NatalReferenceStore, PayloadCatalogStore, ReferenceSystemResolver,
};
use crate::domain::CalculationReferenceData;
use crate::features::natal::catalog::BasicPayloadCatalog;
use crate::features::natal::validate::{
    validate_accidental_condition_triggers, validate_accidental_dignity_condition_references,
    validate_accidental_polarity_bands, validate_accidental_scoring_params,
    validate_aspect_definitions, validate_calculation_references,
    validate_chart_object_signal_profiles, validate_house_axis_references,
    validate_lunar_phase_references, validate_object_sect_affinity_references,
};
use crate::shared::error::RuntimeError;

impl crate::domain::CandidateRequest<crate::domain::CandidateBirth> {
    pub async fn prepare_natal_snapshot<
        R: crate::application::ports::CalculationProfileReader + ?Sized,
    >(
        &self,
        repository: &R,
    ) -> Result<crate::application::chart_context::PreparedBirthCandidate, RuntimeError> {
        crate::application::chart_context::prepare_birth_candidate(repository, self).await
    }
}

pub(super) struct NatalReferenceSnapshot {
    pub(super) chart_objects: Vec<crate::domain::ChartObject>,
    pub(super) aspect_definitions: Vec<crate::domain::AspectDefinition>,
    pub(super) house_system: crate::domain::HouseSystem,
    pub(super) references: CalculationReferenceData,
    pub(super) domicile_rulers: Vec<crate::domain::DomicileRulerReference>,
    pub(super) house_axes: Vec<crate::domain::HouseAxisReference>,
    pub(super) lunar_phases: Vec<crate::domain::LunarPhaseReference>,
    pub(super) accidental_conditions: Vec<crate::domain::AccidentalDignityConditionReference>,
    pub(super) sect_affinities: Vec<crate::domain::ObjectSectAffinityReference>,
    pub(super) catalog: BasicPayloadCatalog,
}

pub(super) struct NatalReferenceSnapshotLoader<'a, P, R> {
    catalogs: &'a P,
    references: &'a R,
}

impl<'a, P, R> NatalReferenceSnapshotLoader<'a, P, R>
where
    P: PayloadCatalogStore,
    R: NatalReferenceStore + ReferenceSystemResolver,
{
    /// Charge les références éditoriales liées et conserve les maîtrises du calcul.
    pub(super) async fn load_candidate(
        &self,
        input: &crate::domain::NatalChartInput,
        projection_version: i32,
        product_code: &str,
    ) -> Result<NatalReferenceSnapshot, RuntimeError> {
        self.load_with_signal_version(input, product_code, projection_version, false, true)
            .await
    }

    pub(super) async fn load_geometry(
        &self,
        input: &crate::domain::NatalChartInput,
        projection_version: i32,
        product_code: &str,
    ) -> Result<NatalReferenceSnapshot, RuntimeError> {
        self.load_with_signal_version(input, product_code, projection_version, true, true)
            .await
    }

    pub(super) fn new(catalogs: &'a P, references: &'a R) -> Self {
        Self {
            catalogs,
            references,
        }
    }

    pub(super) async fn load(
        &self,
        input: &crate::domain::NatalChartInput,
        product_code: &str,
    ) -> Result<NatalReferenceSnapshot, RuntimeError> {
        self.load_with_signal_version(
            input,
            product_code,
            input.reference_version_id,
            false,
            false,
        )
        .await
    }

    async fn load_with_signal_version(
        &self,
        input: &crate::domain::NatalChartInput,
        product_code: &str,
        signal_version: i32,
        geometry_only: bool,
        candidate: bool,
    ) -> Result<NatalReferenceSnapshot, RuntimeError> {
        let metadata = self
            .load_metadata(input.reference_version_id, signal_version, candidate)
            .await?;
        let chart_objects = metadata.objects;
        validate_chart_object_signal_profiles(&chart_objects)?;
        let aspect_definitions = self.references.aspect_definitions().await?;
        let major_aspect_family = self.references.major_aspect_family_reference().await?;
        let catalog = if geometry_only {
            self.catalogs
                .geometric_payload_catalog(
                    product_code,
                    "natal_structured_v14",
                    input.reference_version_id,
                )
                .await?
        } else {
            self.catalogs
                .basic_payload_catalog(
                    product_code,
                    "natal_structured_v14",
                    input.reference_version_id,
                )
                .await?
        };
        validate_aspect_definitions(
            &aspect_definitions,
            catalog.product_scoring.default_major_orb_deg,
            major_aspect_family.expected_aspect_count as usize,
            major_aspect_family.max_default_orb_deg,
        )?;
        let house_system = self.references.house_system(input.house_system_id).await?;
        let references = self
            .load_references(metadata.signs, metadata.houses)
            .await?;
        validate_calculation_references(&references)?;
        let domicile_rulers = self
            .references
            .domicile_ruler_references(input.reference_version_id)
            .await?;
        let house_axes = metadata.house_axes;
        validate_house_axis_references(&house_axes, &references.houses)?;
        let lunar_phases = self.references.lunar_phase_references().await?;
        validate_lunar_phase_references(&lunar_phases)?;
        let accidental_conditions = self
            .references
            .accidental_dignity_condition_references()
            .await?;
        validate_accidental_dignity_condition_references(
            &accidental_conditions,
            &catalog.accidental_triggers,
        )?;
        validate_accidental_condition_triggers(&catalog.accidental_triggers)?;
        validate_accidental_scoring_params(&catalog.accidental_scoring)?;
        validate_accidental_polarity_bands(&catalog.accidental_polarity_bands)?;
        let sect_affinities = metadata.sect_affinities;
        validate_object_sect_affinity_references(&sect_affinities)?;

        Ok(NatalReferenceSnapshot {
            chart_objects,
            aspect_definitions,
            house_system,
            references,
            domicile_rulers,
            house_axes,
            lunar_phases,
            accidental_conditions,
            sect_affinities,
            catalog,
        })
    }

    async fn load_metadata(
        &self,
        calculation: i32,
        projection: i32,
        candidate: bool,
    ) -> Result<crate::application::ports::CandidateReferenceMetadata, RuntimeError> {
        if candidate {
            return self
                .references
                .candidate_reference_metadata(calculation, projection)
                .await;
        }
        Ok(crate::application::ports::CandidateReferenceMetadata {
            objects: self.references.active_chart_objects(projection).await?,
            signs: self.references.sign_references().await?,
            houses: self.references.house_references().await?,
            house_axes: self.references.house_axis_references().await?,
            sect_affinities: self.references.object_sect_affinity_references().await?,
        })
    }

    async fn load_references(
        &self,
        signs: Vec<crate::domain::SignReference>,
        houses: Vec<crate::domain::HouseReference>,
    ) -> Result<CalculationReferenceData, RuntimeError> {
        Ok(CalculationReferenceData {
            tropical_zodiacal_reference_system_id: self
                .references
                .zodiacal_reference_system_id_by_key("tropical")
                .await?,
            geocentric_coordinate_reference_system_id: self
                .references
                .coordinate_reference_system_id_by_key("geocentric")
                .await?,
            signs,
            houses,
            motion_states: self.references.motion_state_references().await?,
            horizon_positions: self.references.horizon_position_references().await?,
            angle_points: self.references.angle_point_references().await?,
        })
    }
}
