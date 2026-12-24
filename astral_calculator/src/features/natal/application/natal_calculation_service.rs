//! Module astral_calculator\src\features\natal\application\natal_calculation_service.rs du moteur astral_calculator.

use std::sync::Arc;

use super::reuse_policy::{NatalReusePolicy, NatalReuseResolution};
use super::snapshot_loader::NatalReferenceSnapshotLoader;
use super::workflow::NatalCalculationWorkflow;
use crate::application::ports::{
    CalculationAttemptStore, CalculationFactStore, CalculationTransactionManager,
    LocalizationCatalog, NatalReferenceStore, PayloadCatalogStore, PayloadStore,
    ReferenceSystemResolver, SignalStore,
};
use crate::astrology::ephemeris::EphemerisEngine;
use crate::domain::{BasicPayload, NatalChartInput, RuntimeOptions};
use crate::features::natal::application::NatalCalculationCapability;
use crate::features::natal::catalog::BasicPayloadCatalog;
use crate::features::natal::catalog::NATAL_PROMPTER_LANGUAGE_CODE;
use crate::shared::error::RuntimeError;
use crate::shared::idempotency::{advisory_lock_key, idempotency_key, input_hash};
use async_trait::async_trait;

/// Structure NatalCalculationService.
pub struct NatalCalculationService<C, P, R, E> {
    calculations: C,
    catalogs: P,
    references: R,
    ephemeris: Arc<E>,
    options: RuntimeOptions,
}

impl<C, P, R, E> NatalCalculationService<C, P, R, E>
where
    C: CalculationTransactionManager
        + CalculationAttemptStore
        + CalculationFactStore
        + PayloadStore
        + SignalStore,
    P: PayloadCatalogStore,
    R: NatalReferenceStore + LocalizationCatalog + ReferenceSystemResolver,
    E: EphemerisEngine,
{
    pub fn new(
        calculations: C,
        catalogs: P,
        references: R,
        ephemeris: Arc<E>,
        options: RuntimeOptions,
    ) -> Self {
        Self {
            calculations,
            catalogs,
            references,
            ephemeris,
            options,
        }
    }

    pub fn options(&self) -> &RuntimeOptions {
        &self.options
    }

    pub async fn calculate_basic(
        &self,
        input: NatalChartInput,
    ) -> Result<BasicPayload, RuntimeError> {
        let (payload, _) = self.calculate_basic_with_catalog(input).await?;
        Ok(payload)
    }

    pub async fn calculate_basic_with_catalog(
        &self,
        input: NatalChartInput,
    ) -> Result<(BasicPayload, BasicPayloadCatalog), RuntimeError> {
        let product_code = input.product_code().to_string();
        let payload_language_id = self
            .payload_language_id(input.language_code.as_deref())
            .await?;
        let input_hash = input_hash(&input)?;
        let idempotency_key = idempotency_key(&input, &self.options)?;
        let lock_key = advisory_lock_key(&idempotency_key);
        let snapshot = NatalReferenceSnapshotLoader::new(&self.catalogs, &self.references)
            .load(&input, &product_code)
            .await?;

        self.ephemeris
            .check_sources(&input, &snapshot.chart_objects)?;

        let mut tx = self.calculations.begin().await?;
        self.calculations
            .lock_idempotency(&mut tx, lock_key)
            .await?;
        let existing = self
            .calculations
            .calculations_for_key(&mut tx, &idempotency_key)
            .await?;
        let reuse_policy = NatalReusePolicy::new(
            &self.calculations,
            &snapshot,
            &product_code,
            self.options.stale_after_seconds,
        );
        let tx = match reuse_policy
            .resolve(&input, payload_language_id, &idempotency_key, &existing, tx)
            .await?
        {
            NatalReuseResolution::Return(payload) => return Ok((payload, snapshot.catalog)),
            NatalReuseResolution::Proceed(tx) => tx,
        };

        NatalCalculationWorkflow::new(
            &self.calculations,
            &self.ephemeris,
            &self.options,
            &snapshot,
        )
        .execute(
            tx,
            input,
            payload_language_id,
            input_hash,
            idempotency_key,
            existing,
        )
        .await
        .map(|payload| (payload, snapshot.catalog))
    }

    async fn payload_language_id(&self, language_code: Option<&str>) -> Result<i32, RuntimeError> {
        let code = language_code.unwrap_or(NATAL_PROMPTER_LANGUAGE_CODE);
        self.references.language_id_for_code(code).await
    }
}

#[async_trait]
impl<C, P, R, E> NatalCalculationCapability for NatalCalculationService<C, P, R, E>
where
    C: CalculationTransactionManager
        + CalculationAttemptStore
        + CalculationFactStore
        + PayloadStore
        + SignalStore
        + Send
        + Sync,
    P: PayloadCatalogStore + Send + Sync,
    R: NatalReferenceStore + LocalizationCatalog + ReferenceSystemResolver + Send + Sync,
    E: EphemerisEngine + Send + Sync,
{
    fn options(&self) -> &RuntimeOptions {
        &self.options
    }

    async fn calculate_basic(&self, input: NatalChartInput) -> Result<BasicPayload, RuntimeError> {
        NatalCalculationService::calculate_basic(self, input).await
    }

    async fn calculate_basic_with_catalog(
        &self,
        input: NatalChartInput,
    ) -> Result<(BasicPayload, BasicPayloadCatalog), RuntimeError> {
        NatalCalculationService::calculate_basic_with_catalog(self, input).await
    }
}

/// Paramètres de la projection éditoriale, indépendants du calcul.
#[derive(Debug, Clone)]
pub struct CandidateProjectionOptions {
    pub client_scope: String,
    pub product_code: String,
    pub language_code: String,
    pub client_idempotency_key: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CandidateNatalResult {
    pub chart_calculation_id: i32,
    pub facts: crate::domain::CalculatedChartFacts,
    pub evidence: crate::domain::GeometricEvidence,
    pub payload: BasicPayload,
    pub identity: crate::application::ports::CandidateFactIdentity,
}

/// Références immuables chargées une fois pour une fenêtre de calcul.
pub struct PreparedCalculationWindow {
    window: crate::shared::time::UtcSecondWindow,
    input: NatalChartInput,
    has_location: bool,
    profile: crate::domain::CalculationProfileSnapshot,
    astrology_profile: crate::domain::AstrologyProfile,
    precision: crate::domain::CivilPrecision,
    snapshot: super::snapshot_loader::NatalReferenceSnapshot,
}

impl PreparedCalculationWindow {
    pub fn window(&self) -> &crate::shared::time::UtcSecondWindow {
        &self.window
    }

    pub fn profile(&self) -> &crate::domain::CalculationProfileSnapshot {
        &self.profile
    }

    pub fn objects(&self) -> &[crate::domain::ChartObject] {
        &self.snapshot.chart_objects
    }

    /// Vérifie l'identité des fichiers aux bornes de chaque segment.
    pub fn source_provenance<E: EphemerisEngine + ?Sized>(
        &self,
        engine: &E,
    ) -> Result<Vec<crate::application::ports::CandidateFactProvenance>, RuntimeError> {
        let mut sources = Vec::new();
        for segment in self.window.segments() {
            for instant in [segment.start, segment.end - chrono::Duration::seconds(1)] {
                let mut input = self.input.clone();
                input.birth_datetime_utc = instant;
                sources.push(crate::application::chart_context::candidate_provenance(
                    engine,
                    &input,
                    &self.snapshot.chart_objects,
                    self.astrology_profile,
                    self.precision.clone(),
                )?);
            }
        }
        Ok(sources)
    }

    /// Vérifie les sources même lorsqu'une progression est déjà terminée.
    pub fn check_sources<E: EphemerisEngine + ?Sized>(
        &self,
        engine: &E,
    ) -> Result<(), RuntimeError> {
        for segment in self.window.segments() {
            let mut input = self.input.clone();
            input.birth_datetime_utc = segment.start;
            engine.check_sources(&input, &self.snapshot.chart_objects)?;
            input.birth_datetime_utc = segment.end - chrono::Duration::seconds(1);
            engine.check_sources(&input, &self.snapshot.chart_objects)?;
        }
        Ok(())
    }

    /// Calcule une seule seconde admissible, sans accès à la base.
    pub fn observe_second<E: EphemerisEngine + ?Sized>(
        &self,
        engine: &E,
        cursor: u64,
        accumulator: &mut crate::astrology::uncertainty::WindowAccumulator,
    ) -> Result<(), RuntimeError> {
        let instant = self
            .window
            .seconds_from(cursor)
            .map_err(RuntimeError::InvalidEngineRequest)?
            .next()
            .ok_or_else(|| RuntimeError::InvalidEngineRequest("window cursor exhausted".into()))?;
        let mut input = self.input.clone();
        input.birth_datetime_utc = instant;
        let facts = engine.calculate_profile_chart(
            &input,
            &self.snapshot.chart_objects,
            &self.snapshot.aspect_definitions,
            self.has_location.then_some(&self.snapshot.house_system),
            &self.snapshot.references,
            &self.profile,
            crate::astrology::profile::ProfileContext::Natal,
        )?;
        let geometry = if self.has_location {
            crate::features::natal::payload::build::build_geometric_evidence(
                &facts,
                &self.profile,
                &self.snapshot.catalog,
                &self.snapshot.accidental_conditions,
                &self.snapshot.sect_affinities,
                &self.snapshot.lunar_phases,
            )?
        } else {
            crate::features::natal::payload::build::build_intrinsic_evidence(
                &facts,
                &self.profile,
                &self.snapshot.catalog,
                &self.snapshot.accidental_conditions,
                &self.snapshot.sect_affinities,
                &self.snapshot.lunar_phases,
            )?
        };
        accumulator
            .observe(instant, &facts, &self.profile, Some(&geometry))
            .map_err(|error| {
                RuntimeError::InvalidRuntimeTable(format!("invalid window facts: {error:?}"))
            })
    }
}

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
    /// Charge les références pour une fenêtre résolue et contrôlée par l'application.
    pub async fn prepare_window(
        &self,
        prepared: crate::application::chart_context::PreparedBirthCandidate,
        window: crate::shared::time::UtcSecondWindow,
        product_code: &str,
    ) -> Result<PreparedCalculationWindow, RuntimeError> {
        let first = window
            .seconds_from(0)
            .map_err(RuntimeError::InvalidEngineRequest)?
            .next()
            .ok_or_else(|| RuntimeError::InvalidEngineRequest("empty window".into()))?;
        let input = self
            .candidate_input_at(&prepared, first, product_code)
            .await?;
        let mut tx = self.calculations.begin().await?;
        let version = self
            .calculations
            .candidate_projection_reference(&mut tx, input.reference_version_id)
            .await?;
        self.calculations.commit(tx).await?;
        let snapshot = NatalReferenceSnapshotLoader::new(&self.catalogs, &self.references)
            .load_candidate(&input, version, product_code)
            .await?;
        Ok(PreparedCalculationWindow {
            window,
            input,
            has_location: prepared.request.input.location.is_some(),
            astrology_profile: prepared.request.selection.astrology_profile,
            precision: prepared.request.input.precision,
            profile: prepared.profile,
            snapshot,
        })
    }

    async fn candidate_input_at(
        &self,
        prepared: &crate::application::chart_context::PreparedBirthCandidate,
        instant: chrono::DateTime<chrono::Utc>,
        product_code: &str,
    ) -> Result<NatalChartInput, RuntimeError> {
        let systems = &prepared.request.input.systems;
        let location = prepared.request.input.location.as_ref();
        Ok(NatalChartInput {
            subject_label: None,
            birth_datetime_utc: instant,
            // Ces coordonnées sont ignorées par le calcul géocentrique sans lieu.
            latitude_deg: location.map_or(0.0, |l| l.latitude_deg),
            longitude_deg: location.map_or(0.0, |l| l.longitude_deg),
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
            product_code: Some(product_code.into()),
            language_code: None,
            client_idempotency_key: None,
        })
    }

    /// Calcule ou relit les faits exacts, puis construit une variante éditoriale.
    pub async fn calculate_candidate(
        &self,
        request: crate::domain::CandidateRequest<crate::domain::CandidateBirth>,
        projection: CandidateProjectionOptions,
    ) -> Result<CandidateNatalResult, RuntimeError> {
        let prepared = request.prepare_natal_snapshot(&self.references).await?;
        let input = self.candidate_input(&prepared, &projection).await?;
        if projection.client_scope.trim().is_empty()
            || projection.product_code.trim().is_empty()
            || projection.language_code.trim().is_empty()
        {
            return Err(RuntimeError::InvalidEngineRequest(
                "candidate editorial scope is required".into(),
            ));
        }
        let language = self
            .references
            .language_id_for_code(&projection.language_code)
            .await?;
        let mut tx = self.calculations.begin().await?;
        let projection_version = self
            .calculations
            .candidate_projection_reference(&mut tx, input.reference_version_id)
            .await?;
        self.calculations.commit(tx).await?;
        let snapshot = NatalReferenceSnapshotLoader::new(&self.catalogs, &self.references)
            .load_candidate(&input, projection_version, &projection.product_code)
            .await?;
        let context = super::workflow::CandidateWorkflowContext {
            input: &input,
            projection: &projection,
            language,
            snapshot: &snapshot,
            objects: &snapshot.chart_objects,
            profile: &prepared.profile,
            projection_version,
            precision: prepared.request.input.precision.clone(),
            astrology_profile: prepared.request.selection.astrology_profile,
        };
        super::workflow::execute_candidate(
            &self.calculations,
            self.ephemeris.clone(),
            &self.options,
            context,
        )
        .await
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
