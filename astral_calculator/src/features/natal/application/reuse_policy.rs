use crate::application::ports::{CalculationAttemptStore, CalculationFactStore};
use crate::domain::{BasicPayload, CalculatedChartFacts};
use crate::features::natal::payload::validate::{
    has_current_rulership_references, is_current_basic_payload,
};
use crate::features::natal::signals::aggregate_basic_signals;
use crate::shared::error::RuntimeError;

pub(super) async fn obtain_candidate_facts<C, E>(
    store: &C,
    engine: std::sync::Arc<E>,
    options: &crate::domain::RuntimeOptions,
    context: &super::workflow::CandidateWorkflowContext<'_>,
    identity: &crate::application::ports::CandidateFactIdentity,
    hash: &str,
    key: &str,
) -> Result<i32, RuntimeError>
where
    C: crate::application::ports::CandidateChartStore
        + CalculationAttemptStore
        + CalculationFactStore,
    E: crate::astrology::ephemeris::EphemerisEngine + Send + Sync + 'static,
{
    use crate::application::chart_context::verify_candidate_async;
    use crate::application::ports::NewCandidateChart;
    use crate::shared::idempotency::advisory_lock_key;
    let mut tx = store.begin().await?;
    store
        .lock_idempotency(&mut tx, advisory_lock_key(key))
        .await?;
    let attempts = store.calculations_for_key(&mut tx, key).await?;
    if let Some(attempt) = attempts.first() {
        let chart = store
            .read_candidate_in_tx(&mut tx, attempt.id)
            .await?
            .ok_or_else(|| RuntimeError::InvalidEngineRequest("incompatible natal chart".into()))?;
        if chart.input_hash != hash
            || chart.identity.projection_reference_version_id != context.projection_version
        {
            return Err(RuntimeError::InvalidEngineRequest(
                "natal idempotency conflict".into(),
            ));
        }
        verify_candidate_async(
            &chart,
            context.profile,
            context.objects,
            engine,
            options,
            &context.projection.client_scope,
        )
        .await?;
        store.commit(tx).await?;
        return Ok(chart.id);
    }
    let facts = calculate_candidate_facts(engine.clone(), context).await?;
    crate::application::chart_context::validate_candidate_facts(&facts, context.profile)?;
    crate::application::chart_context::validate_candidate_systems(&facts, context.input)?;
    let observed = crate::application::chart_context::candidate_provenance_async(
        engine,
        context.input,
        context.objects,
        context.astrology_profile,
        context.precision.clone(),
    )
    .await?;
    if serde_json::to_value(observed)? != serde_json::to_value(&identity.provenance)? {
        return Err(RuntimeError::EphemerisUnavailable(
            "Swiss sources changed during calculation".into(),
        ));
    }
    let id = store
        .insert_candidate(
            &mut tx,
            NewCandidateChart {
                input: context.input,
                options,
                input_hash: hash,
                idempotency_key: key,
                execution_attempt: 1,
                identity,
            },
        )
        .await?;
    store.persist_facts(&mut tx, id, &facts).await?;
    store.mark_completed(&mut tx, id).await?;
    store.commit(tx).await?;
    Ok(id)
}

pub(super) async fn project_candidate<C, E>(
    store: &C,
    engine: std::sync::Arc<E>,
    options: &crate::domain::RuntimeOptions,
    context: &super::workflow::CandidateWorkflowContext<'_>,
    id: i32,
    hash: &str,
    key: &str,
) -> Result<super::natal_calculation_service::CandidateNatalResult, RuntimeError>
where
    C: crate::application::ports::CandidateChartStore,
    E: crate::astrology::ephemeris::EphemerisEngine + Send + Sync + 'static,
{
    use crate::application::chart_context::verify_candidate_async;
    use crate::shared::idempotency::advisory_lock_key;
    let mut tx = store.begin().await?;
    store
        .lock_idempotency(&mut tx, advisory_lock_key(key))
        .await?;
    let chart = store
        .read_candidate_in_tx(&mut tx, id)
        .await?
        .ok_or_else(|| RuntimeError::InvalidEngineRequest("candidate chart missing".into()))?;
    if chart.input_hash != hash
        || chart.identity.projection_reference_version_id != context.projection_version
    {
        return Err(RuntimeError::InvalidEngineRequest(
            "candidate changed during projection".into(),
        ));
    }
    verify_candidate_async(
        &chart,
        context.profile,
        context.objects,
        engine,
        options,
        &context.projection.client_scope,
    )
    .await?;
    let aspects = store.projection_aspects_in_tx(&mut tx, id).await?;
    let mut projection_facts = chart.facts.clone();
    projection_facts.aspects = aspects;
    let (built, evidence) =
        build_candidate_projection(context, id, &chart.facts, &projection_facts)?;
    if built.reference_version_id != context.input.reference_version_id
        || built.chart_calculation_id != id
        || built.product_code != context.projection.product_code
    {
        return Err(RuntimeError::InvalidRuntimeTable(
            "invalid candidate projection identity".into(),
        ));
    }
    if !is_current_basic_payload(
        &built,
        &context.snapshot.catalog.projection_reason_definitions,
        &context.snapshot.house_axes,
    ) {
        return Err(RuntimeError::InvalidRuntimeTable(
            "invalid candidate projection structure".into(),
        ));
    }
    let rulers = crate::astrology::rulership::selected_rulership_references(
        &chart.facts.positions,
        context.profile,
        &context.snapshot.domicile_rulers,
    )?;
    if !has_current_rulership_references(&built, &rulers) {
        return Err(RuntimeError::InvalidRuntimeTable(
            "invalid candidate projection rulers".into(),
        ));
    }
    let existing = store
        .candidate_payload_in_tx(
            &mut tx,
            id,
            &context.projection.product_code,
            Some(context.language),
        )
        .await?;
    let payload = match existing {
        Some(payload) if serde_json::to_value(&payload)? == serde_json::to_value(&built)? => {
            payload
        }
        _ => {
            store
                .persist_candidate_payload(
                    &mut tx,
                    context.projection_version,
                    &context.projection.product_code,
                    Some(context.language),
                    &built,
                )
                .await?;
            built
        }
    };
    let fact_data = super::workflow::CandidateFactData::from_context(&chart, &evidence, context);
    store.commit(tx).await?;
    Ok(super::natal_calculation_service::CandidateNatalResult {
        chart_calculation_id: id,
        facts: chart.facts,
        evidence,
        payload,
        identity: chart.identity,
        catalog: context.snapshot.catalog.clone(),
        input: chart.input,
        fact_data: std::sync::Arc::new(fact_data),
    })
}

async fn calculate_candidate_facts<E>(
    engine: std::sync::Arc<E>,
    context: &super::workflow::CandidateWorkflowContext<'_>,
) -> Result<CalculatedChartFacts, RuntimeError>
where
    E: crate::astrology::ephemeris::EphemerisEngine + Send + Sync + 'static,
{
    let input = context.input.clone();
    let objects = context.objects.to_vec();
    let aspects = context.snapshot.aspect_definitions.clone();
    let houses = context.snapshot.house_system.clone();
    let profile = context.profile.clone();
    let refs = &context.snapshot.references;
    let references = crate::domain::CalculationReferenceData {
        tropical_zodiacal_reference_system_id: refs.tropical_zodiacal_reference_system_id,
        geocentric_coordinate_reference_system_id: refs.geocentric_coordinate_reference_system_id,
        signs: refs.signs.clone(),
        houses: refs.houses.clone(),
        motion_states: refs.motion_states.clone(),
        horizon_positions: refs.horizon_positions.clone(),
        angle_points: refs.angle_points.clone(),
    };
    tokio::task::spawn_blocking(move || {
        engine.calculate_profile_chart(
            &input,
            &objects,
            &aspects,
            Some(&houses),
            &references,
            &profile,
            crate::astrology::profile::ProfileContext::Natal,
        )
    })
    .await
    .map_err(|error| RuntimeError::Ephemeris(format!("calculation task failed: {error}")))?
}

fn build_candidate_projection(
    context: &super::workflow::CandidateWorkflowContext<'_>,
    id: i32,
    facts: &crate::domain::CalculatedChartFacts,
    labeled_facts: &crate::domain::CalculatedChartFacts,
) -> Result<(BasicPayload, crate::domain::GeometricEvidence), RuntimeError> {
    use crate::domain::InterpretationSignalRow;
    use crate::features::natal::payload::build::{
        build_candidate_payload, BasicPayloadBuilderInput,
    };
    let signals: Vec<_> = aggregate_basic_signals(
        labeled_facts,
        &context.snapshot.catalog,
        &context.projection.language_code,
    )
    .into_iter()
    .filter(|s| s.suppression_state == "active")
    .enumerate()
    .map(|(index, s)| InterpretationSignalRow {
        id: index as i32 + 1,
        signal_key: s.signal_key,
        theme_code: s.theme_code,
        title: s.title,
        summary: s.summary,
        priority_score: s.priority_score,
        confidence_score: s.confidence_score,
        payload_json: s.payload_json,
    })
    .collect();
    build_candidate_payload(
        BasicPayloadBuilderInput {
            chart_calculation_id: id,
            input: context.input,
            positions: &facts.positions,
            signals: &signals,
            domicile_rulers: &context.snapshot.domicile_rulers,
            house_axes: &context.snapshot.house_axes,
            lunar_phases: &context.snapshot.lunar_phases,
            accidental_conditions: &context.snapshot.accidental_conditions,
            sect_affinities: &context.snapshot.sect_affinities,
            catalog: &context.snapshot.catalog,
            language_code: &context.projection.language_code,
        },
        facts,
        context.profile,
    )
}

/// Revalide et sérialise les faits sans construire de projection éditoriale.
pub(super) async fn read_candidate_facts<C, E>(
    store: &C,
    engine: std::sync::Arc<E>,
    options: &crate::domain::RuntimeOptions,
    context: &super::workflow::CandidateWorkflowContext<'_>,
    id: i32,
    hash: &str,
    key: &str,
) -> Result<super::workflow::CandidateFactData, RuntimeError>
where
    C: crate::application::ports::CandidateChartStore,
    E: crate::astrology::ephemeris::EphemerisEngine + Send + Sync + 'static,
{
    use crate::application::chart_context::verify_candidate_async;
    use crate::features::natal::payload::build::build_geometric_evidence;
    use crate::shared::idempotency::advisory_lock_key;

    let mut tx = store.begin().await?;
    store
        .lock_idempotency(&mut tx, advisory_lock_key(key))
        .await?;
    let chart = store
        .read_candidate_in_tx(&mut tx, id)
        .await?
        .ok_or_else(|| RuntimeError::InvalidEngineRequest("candidate chart missing".into()))?;
    if chart.input_hash != hash
        || chart.identity.projection_reference_version_id != context.projection_version
    {
        return Err(RuntimeError::InvalidEngineRequest(
            "candidate changed during fact reading".into(),
        ));
    }
    verify_candidate_async(
        &chart,
        context.profile,
        context.objects,
        engine,
        options,
        &context.projection.client_scope,
    )
    .await?;
    let evidence = build_geometric_evidence(
        &chart.facts,
        context.profile,
        &context.snapshot.catalog,
        &context.snapshot.accidental_conditions,
        &context.snapshot.sect_affinities,
        &context.snapshot.lunar_phases,
    )?;
    let facts = super::workflow::CandidateFactData::from_context(&chart, &evidence, context);
    store.commit(tx).await?;
    Ok(facts)
}
