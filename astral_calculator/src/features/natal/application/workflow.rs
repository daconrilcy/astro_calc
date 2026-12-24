use std::sync::Arc;

use super::snapshot_loader::NatalReferenceSnapshot;
use crate::application::ports::{
    CalculationAttempt, CalculationAttemptStore, CalculationFactStore, CalculationProgressState,
    CalculationTransactionManager, PayloadStore, SignalStore,
};
use crate::astrology::ephemeris::EphemerisEngine;
use crate::domain::{BasicPayload, CalculatedChartFacts, NatalChartInput, RuntimeOptions};
use crate::features::natal::payload::build::build_basic_payload_with_accidental_references;
use crate::features::natal::signals::aggregate_basic_signals;
use crate::shared::error::RuntimeError;

pub(super) struct NatalCalculationWorkflow<'a, C, E> {
    calculations: &'a C,
    ephemeris: &'a Arc<E>,
    options: &'a RuntimeOptions,
    snapshot: &'a NatalReferenceSnapshot,
}

impl<'a, C, E> NatalCalculationWorkflow<'a, C, E>
where
    C: CalculationTransactionManager
        + CalculationAttemptStore
        + CalculationFactStore
        + PayloadStore
        + SignalStore,
    E: EphemerisEngine,
{
    pub(super) fn new(
        calculations: &'a C,
        ephemeris: &'a Arc<E>,
        options: &'a RuntimeOptions,
        snapshot: &'a NatalReferenceSnapshot,
    ) -> Self {
        Self {
            calculations,
            ephemeris,
            options,
            snapshot,
        }
    }

    pub(super) async fn execute(
        &self,
        mut tx: C::Tx,
        input: NatalChartInput,
        payload_language_id: i32,
        input_hash: String,
        idempotency_key: String,
        existing: Vec<CalculationAttempt>,
    ) -> Result<BasicPayload, RuntimeError> {
        let next_attempt = existing
            .first()
            .map(|row| row.execution_attempt + 1)
            .unwrap_or(1);
        let chart_calculation_id = self
            .calculations
            .insert_running_calculation(
                &mut tx,
                &input,
                self.options,
                &input_hash,
                &idempotency_key,
                next_attempt,
            )
            .await?;
        self.calculations
            .heartbeat(
                &mut tx,
                chart_calculation_id,
                CalculationProgressState::CalculatingFacts,
            )
            .await?;

        let facts = match self.ephemeris.calculate_chart(
            &input,
            &self.snapshot.chart_objects,
            &self.snapshot.aspect_definitions,
            &self.snapshot.house_system,
            &self.snapshot.references,
        ) {
            Ok(value) => value,
            Err(error) => {
                self.calculations
                    .mark_failed(&mut tx, chart_calculation_id, &error)
                    .await?;
                self.calculations.commit(tx).await?;
                return Err(error);
            }
        };

        self.calculations
            .persist_facts(&mut tx, chart_calculation_id, &facts)
            .await?;
        self.calculations
            .heartbeat(
                &mut tx,
                chart_calculation_id,
                CalculationProgressState::AggregatingSignals,
            )
            .await?;
        let aspects = self
            .calculations
            .aspects_for_payload_in_tx(&mut tx, chart_calculation_id)
            .await?;
        let enriched_facts = CalculatedChartFacts {
            positions: facts.positions,
            house_cusps: Vec::new(),
            aspects,
        };
        let signal_drafts = aggregate_basic_signals(
            &enriched_facts,
            &self.snapshot.catalog,
            input.language_code.as_deref().unwrap_or("en"),
        );
        let signal_rows = self
            .calculations
            .persist_signals(
                &mut tx,
                chart_calculation_id,
                input.reference_version_id,
                &signal_drafts,
            )
            .await?;

        self.calculations
            .heartbeat(
                &mut tx,
                chart_calculation_id,
                CalculationProgressState::BuildingPayload,
            )
            .await?;
        let payload = build_basic_payload_with_accidental_references(
            chart_calculation_id,
            &input,
            &enriched_facts.positions,
            &signal_rows,
            &self.snapshot.domicile_rulers,
            &self.snapshot.house_axes,
            &self.snapshot.lunar_phases,
            &self.snapshot.accidental_conditions,
            &self.snapshot.sect_affinities,
            &self.snapshot.catalog,
            input.language_code.as_deref().unwrap_or("en"),
        );
        self.calculations
            .persist_basic_payload(&mut tx, &input, Some(payload_language_id), &payload)
            .await?;
        self.calculations
            .mark_completed(&mut tx, chart_calculation_id)
            .await?;
        self.calculations.commit(tx).await?;

        Ok(payload)
    }
}

pub(super) struct CandidateWorkflowContext<'a> {
    pub input: &'a NatalChartInput,
    pub projection: &'a super::natal_calculation_service::CandidateProjectionOptions,
    pub language: i32,
    pub zodiacal_label: &'a str,
    pub coordinate_label: &'a str,
    pub snapshot: &'a NatalReferenceSnapshot,
    pub objects: &'a [crate::domain::ChartObject],
    pub profile: &'a crate::domain::CalculationProfileSnapshot,
    pub projection_version: i32,
    pub precision: crate::domain::CivilPrecision,
    pub astrology_profile: crate::domain::AstrologyProfile,
}

pub(super) async fn execute_candidate<C, E>(
    store: &C,
    engine: std::sync::Arc<E>,
    options: &RuntimeOptions,
    context: CandidateWorkflowContext<'_>,
) -> Result<super::natal_calculation_service::CandidateNatalResult, RuntimeError>
where
    C: crate::application::ports::CandidateChartStore
        + CalculationAttemptStore
        + CalculationFactStore,
    E: EphemerisEngine + Send + Sync + 'static,
{
    let (id, hash, key) = candidate_id(store, engine.clone(), options, &context).await?;
    super::reuse_policy::project_candidate(store, engine, options, &context, id, &hash, &key).await
}

async fn candidate_id<C, E>(
    store: &C,
    engine: std::sync::Arc<E>,
    options: &RuntimeOptions,
    context: &CandidateWorkflowContext<'_>,
) -> Result<(i32, String, String), RuntimeError>
where
    C: crate::application::ports::CandidateChartStore
        + CalculationAttemptStore
        + CalculationFactStore,
    E: EphemerisEngine + Send + Sync + 'static,
{
    use crate::application::chart_context::candidate_provenance_async;
    use crate::application::ports::CandidateFactIdentity;
    use crate::shared::idempotency::candidate_fact_key;
    let provenance = candidate_provenance_async(
        engine.clone(),
        context.input,
        context.objects,
        context.astrology_profile,
        context.precision.clone(),
    )
    .await?;
    let identity = CandidateFactIdentity {
        calculation_profile_version_id: context.profile.profile.id,
        projection_reference_version_id: context.projection_version,
        provenance,
    };
    let (hash, key) = candidate_fact_key(
        context.input,
        &identity,
        &context.profile.version,
        options,
        &context.projection.client_scope,
        context.projection.client_idempotency_key.as_deref(),
    )?;
    let id = super::reuse_policy::obtain_candidate_facts(
        store,
        engine.clone(),
        options,
        context,
        &identity,
        &hash,
        &key,
    )
    .await?;
    Ok((id, hash, key))
}

pub(super) async fn execute_candidate_facts<C, E>(
    store: &C,
    engine: std::sync::Arc<E>,
    options: &RuntimeOptions,
    context: CandidateWorkflowContext<'_>,
) -> Result<CandidateFactData, RuntimeError>
where
    C: crate::application::ports::CandidateChartStore
        + CalculationAttemptStore
        + CalculationFactStore,
    E: EphemerisEngine + Send + Sync + 'static,
{
    let (id, hash, key) = candidate_id(store, engine.clone(), options, &context).await?;
    super::reuse_policy::read_candidate_facts(store, engine, options, &context, id, &hash, &key)
        .await
}

use super::natal_calculation_service::{CandidateNatalResult, CandidateProjectionOptions};
use crate::application::ports::{
    LocalizationCatalog, NatalReferenceStore, PayloadCatalogStore, ReferenceSystemResolver,
};
use async_trait::async_trait;
#[async_trait]
pub trait CandidateNatalCapability: Send + Sync {
    async fn candidate_natal_facts(
        &self,
        request: crate::domain::CandidateRequest<crate::domain::CandidateBirth>,
        projection: CandidateProjectionOptions,
    ) -> Result<CandidateFactData, RuntimeError>;

    async fn candidate_sign_data(
        &self,
        request: crate::domain::CandidateRequest<crate::domain::CandidateBirth>,
        projection: CandidateProjectionOptions,
    ) -> Result<(CandidateFactData, Vec<crate::domain::ChartObject>), RuntimeError>;
    async fn candidate_sky_data(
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
    >;
    async fn candidate_natal(
        &self,
        request: crate::domain::CandidateRequest<crate::domain::CandidateBirth>,
        projection: CandidateProjectionOptions,
    ) -> Result<CandidateNatalResult, RuntimeError>;
}

#[async_trait]
impl<C, P, R, E> CandidateNatalCapability
    for super::natal_calculation_service::NatalCalculationService<C, P, R, E>
where
    C: crate::application::ports::CandidateChartStore
        + CalculationAttemptStore
        + CalculationFactStore
        + Send
        + Sync,
    P: PayloadCatalogStore + Send + Sync,
    R: NatalReferenceStore
        + LocalizationCatalog
        + ReferenceSystemResolver
        + crate::application::ports::CalculationProfileReader
        + Send
        + Sync,
    E: EphemerisEngine + Send + Sync + 'static,
{
    async fn candidate_natal_facts(
        &self,
        request: crate::domain::CandidateRequest<crate::domain::CandidateBirth>,
        projection: CandidateProjectionOptions,
    ) -> Result<CandidateFactData, RuntimeError> {
        self.calculate_candidate_facts(request, projection).await
    }

    async fn candidate_sign_data(
        &self,
        request: crate::domain::CandidateRequest<crate::domain::CandidateBirth>,
        projection: CandidateProjectionOptions,
    ) -> Result<(CandidateFactData, Vec<crate::domain::ChartObject>), RuntimeError> {
        super::natal_calculation_service::NatalCalculationService::candidate_sign_data(
            self, request, projection,
        )
        .await
    }
    async fn candidate_sky_data(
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
        super::natal_calculation_service::NatalCalculationService::candidate_sky_data(
            self, request, projection,
        )
        .await
    }
    async fn candidate_natal(
        &self,
        request: crate::domain::CandidateRequest<crate::domain::CandidateBirth>,
        projection: CandidateProjectionOptions,
    ) -> Result<CandidateNatalResult, RuntimeError> {
        self.calculate_candidate(request, projection).await
    }
}

/// Verified inputs for the facade's independent fact view.
pub struct CandidateFactData {
    pub chart: crate::application::ports::StoredCandidateChart,
    pub profile: crate::domain::CalculationProfileSnapshot,
    pub evidence: crate::domain::GeometricEvidence,
    pub objects: Vec<crate::domain::ChartObject>,
    pub references: crate::domain::CalculationReferenceData,
    pub house_system: crate::domain::HouseSystem,
    pub essential_rules: Vec<crate::domain::EssentialDignityRuleReference>,
    pub zodiacal_label: String,
    pub coordinate_label: String,
    pub sect: crate::domain::BasicSectContext,
}

impl CandidateFactData {
    pub(super) fn from_context(
        chart: &crate::application::ports::StoredCandidateChart,
        evidence: &crate::domain::GeometricEvidence,
        context: &CandidateWorkflowContext<'_>,
    ) -> Self {
        use crate::features::natal::payload::rules::chart_context::{
            chart_sect_for_sun_horizon, horizon_position_code_for_fact, visibility_source_for_fact,
        };
        let sun = chart
            .facts
            .positions
            .iter()
            .find(|position| position.object_code == "sun");
        let horizon = sun.and_then(horizon_position_code_for_fact);
        let sect = crate::domain::BasicSectContext {
            chart_sect: horizon
                .as_deref()
                .and_then(chart_sect_for_sun_horizon)
                .map(str::to_string),
            sun_horizon_position: horizon,
            source: sun.map(visibility_source_for_fact),
        };
        Self {
            sect,
            chart: chart.clone(),
            profile: context.profile.clone(),
            evidence: evidence.clone(),
            objects: context.objects.to_vec(),
            references: crate::domain::CalculationReferenceData {
                tropical_zodiacal_reference_system_id: context
                    .snapshot
                    .references
                    .tropical_zodiacal_reference_system_id,
                geocentric_coordinate_reference_system_id: context
                    .snapshot
                    .references
                    .geocentric_coordinate_reference_system_id,
                signs: context.snapshot.references.signs.clone(),
                houses: context.snapshot.references.houses.clone(),
                motion_states: context.snapshot.references.motion_states.clone(),
                horizon_positions: context.snapshot.references.horizon_positions.clone(),
                angle_points: context.snapshot.references.angle_points.clone(),
            },
            house_system: context.snapshot.house_system.clone(),
            essential_rules: context.snapshot.catalog.essential_dignity_rules.clone(),
            zodiacal_label: context.zodiacal_label.into(),
            coordinate_label: context.coordinate_label.into(),
        }
    }
}

impl std::fmt::Debug for CandidateFactData {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CandidateFactData")
            .field("chart_id", &self.chart.id)
            .finish_non_exhaustive()
    }
}
