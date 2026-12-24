use super::super::{snapshot_loader, workflow};
use super::*;

impl<C, P, R, E> NatalCalculationService<C, P, R, E>
where
    C: crate::application::ports::CandidateChartStore
        + CalculationAttemptStore
        + CalculationFactStore,
    P: PayloadCatalogStore,
    R: NatalReferenceStore
        + LocalizationCatalog
        + ReferenceSystemResolver
        + crate::application::ports::CalculationProfileReader,
    E: EphemerisEngine + Send + Sync + 'static,
{
    /// Calcule ou relit les faits exacts, puis construit une variante éditoriale.
    pub async fn calculate_candidate(
        &self,
        request: crate::domain::CandidateRequest<crate::domain::CandidateBirth>,
        projection: CandidateProjectionOptions,
    ) -> Result<CandidateNatalResult, RuntimeError> {
        let prepared = self
            .prepare_candidate_calculation(request, &projection, false)
            .await?;
        let context = prepared.context(&projection);
        workflow::execute_candidate(
            &self.calculations,
            self.ephemeris.clone(),
            &self.options,
            context,
        )
        .await
    }

    /// Lit les faits exacts indépendamment de la disponibilité de la projection.
    pub async fn calculate_candidate_facts(
        &self,
        request: crate::domain::CandidateRequest<crate::domain::CandidateBirth>,
        projection: CandidateProjectionOptions,
    ) -> Result<workflow::CandidateFactData, RuntimeError> {
        let prepared = self
            .prepare_candidate_calculation(request, &projection, true)
            .await?;
        workflow::execute_candidate_facts(
            &self.calculations,
            self.ephemeris.clone(),
            &self.options,
            prepared.context(&projection),
        )
        .await
    }

    pub async fn candidate_sign_data(
        &self,
        request: crate::domain::CandidateRequest<crate::domain::CandidateBirth>,
        projection: CandidateProjectionOptions,
    ) -> Result<(workflow::CandidateFactData, Vec<crate::domain::ChartObject>), RuntimeError> {
        let prepared = self
            .prepare_candidate_calculation(request, &projection, true)
            .await?;
        let facts = workflow::execute_candidate_facts(
            &self.calculations,
            self.ephemeris.clone(),
            &self.options,
            prepared.context(&projection),
        )
        .await?;
        Ok((facts, prepared.snapshot.chart_objects))
    }
    pub async fn candidate_sky_data(
        &self,
        request: crate::domain::CandidateRequest<crate::domain::CandidateBirth>,
        projection: CandidateProjectionOptions,
    ) -> Result<
        (
            crate::astrology::uncertainty::WindowSummary,
            crate::domain::CalculationProfileSnapshot,
            Vec<crate::domain::ChartObject>,
        ),
        RuntimeError,
    > {
        if projection.client_scope.trim().is_empty() || projection.product_code.trim().is_empty() {
            return Err(RuntimeError::InvalidEngineRequest(
                "candidate scope required".into(),
            ));
        }
        let prepared = request.prepare_natal_snapshot(&self.references).await?;
        if prepared.request.input.location.is_some() {
            return Err(RuntimeError::InvalidEngineRequest(
                "geocentric scope requires no location".into(),
            ));
        }
        let instant = prepared
            .precision
            .exact_utc
            .ok_or_else(|| RuntimeError::InvalidEngineRequest("exact instant required".into()))?;
        let window = crate::shared::time::UtcSecondWindow::exact(instant)
            .map_err(RuntimeError::InvalidEngineRequest)?;
        let calculation = self
            .prepare_window(prepared, window, &projection.product_code)
            .await?;
        let engine = self.ephemeris.clone();
        tokio::task::spawn_blocking(move || {
            let mut accumulator = crate::astrology::uncertainty::WindowAccumulator::default();
            calculation.observe_second(engine.as_ref(), 0, &mut accumulator)?;
            let summary = accumulator.finish().map_err(|error| {
                RuntimeError::InvalidRuntimeTable(format!("invalid sky facts: {error:?}"))
            })?;
            Ok((
                summary,
                calculation.profile().clone(),
                calculation.objects().to_vec(),
            ))
        })
        .await
        .map_err(|error| RuntimeError::Ephemeris(format!("sky task failed: {error}")))?
    }
    async fn prepare_candidate_calculation(
        &self,
        request: crate::domain::CandidateRequest<crate::domain::CandidateBirth>,
        projection: &CandidateProjectionOptions,
        geometry_only: bool,
    ) -> Result<PreparedCandidateCalculation, RuntimeError> {
        let prepared = request.prepare_natal_snapshot(&self.references).await?;
        let input = self.candidate_input(&prepared, projection).await?;
        if projection.client_scope.trim().is_empty()
            || projection.product_code.trim().is_empty()
            || projection.language_code.trim().is_empty()
        {
            return Err(RuntimeError::InvalidEngineRequest(
                "candidate editorial scope is required".into(),
            ));
        }
        let language = if geometry_only {
            0
        } else {
            self.references
                .language_id_for_code(&projection.language_code)
                .await?
        };
        let mut tx = self.calculations.begin().await?;
        let projection_version = if geometry_only {
            self.calculations
                .candidate_fact_reference(&mut tx, input.reference_version_id)
                .await?
        } else {
            self.calculations
                .candidate_projection_reference(&mut tx, input.reference_version_id)
                .await?
        };
        self.calculations.commit(tx).await?;
        let loader = NatalReferenceSnapshotLoader::new(&self.catalogs, &self.references);
        let snapshot = if geometry_only {
            loader
                .load_geometry(&input, projection_version, &projection.product_code)
                .await?
        } else {
            loader
                .load_candidate(&input, projection_version, &projection.product_code)
                .await?
        };
        let zodiacal_label = self
            .references
            .zodiacal_reference_system_display_name(input.zodiacal_reference_system_id)
            .await?;
        let coordinate_label = self
            .references
            .coordinate_reference_system_display_name(input.coordinate_reference_system_id)
            .await?;
        Ok(PreparedCandidateCalculation {
            input,
            language,
            snapshot,
            zodiacal_label,
            coordinate_label,
            profile: prepared.profile,
            projection_version,
            precision: prepared.request.input.precision,
            astrology_profile: prepared.request.selection.astrology_profile,
        })
    }

    async fn candidate_input(
        &self,
        prepared: &crate::application::chart_context::PreparedBirthCandidate,
        projection: &CandidateProjectionOptions,
    ) -> Result<NatalChartInput, RuntimeError> {
        let invalid = || {
            RuntimeError::InvalidEngineRequest("exact natal location and precision required".into())
        };
        let instant = prepared.precision.exact_utc.ok_or_else(invalid)?;
        let location = prepared
            .request
            .input
            .location
            .as_ref()
            .ok_or_else(invalid)?;
        let systems = &prepared.request.input.systems;
        Ok(NatalChartInput {
            subject_label: prepared.request.subject_label.clone(),
            birth_datetime_utc: instant,
            latitude_deg: location.latitude_deg,
            longitude_deg: location.longitude_deg,
            altitude_m: None,
            reference_version_id: prepared.profile.profile.reference_version_id,
            calculation_profile_id: None,
            zodiacal_reference_system_id: self
                .references
                .zodiacal_reference_system_id_by_key(&systems.zodiacal_reference_system)
                .await?,
            coordinate_reference_system_id: self
                .references
                .coordinate_reference_system_id_by_key(&systems.coordinate_reference_system)
                .await?,
            house_system_id: self
                .references
                .house_system_id_by_code(&systems.house_system)
                .await?,
            product_code: Some(projection.product_code.clone()),
            language_code: Some(projection.language_code.clone()),
            client_idempotency_key: projection.client_idempotency_key.clone(),
        })
    }
}

struct PreparedCandidateCalculation {
    input: NatalChartInput,
    zodiacal_label: String,
    coordinate_label: String,
    language: i32,
    snapshot: snapshot_loader::NatalReferenceSnapshot,
    profile: crate::domain::CalculationProfileSnapshot,
    projection_version: i32,
    precision: crate::domain::CivilPrecision,
    astrology_profile: crate::domain::AstrologyProfile,
}

impl PreparedCandidateCalculation {
    fn context<'a>(
        &'a self,
        projection: &'a CandidateProjectionOptions,
    ) -> workflow::CandidateWorkflowContext<'a> {
        workflow::CandidateWorkflowContext {
            input: &self.input,
            projection,
            language: self.language,
            snapshot: &self.snapshot,
            zodiacal_label: &self.zodiacal_label,
            coordinate_label: &self.coordinate_label,
            objects: &self.snapshot.chart_objects,
            profile: &self.profile,
            projection_version: self.projection_version,
            precision: self.precision.clone(),
            astrology_profile: self.astrology_profile,
        }
    }
}
