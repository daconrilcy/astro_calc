use crate::application::calculation_references::load_calculation_profile;
use crate::application::calculation_references::load_calculation_reference_data;
use crate::application::ports::CalculationProfileReader;
use crate::application::ports::{
    NatalReferenceStore, ReferenceSystemResolver, ReferenceVersionProvider,
};
use crate::domain::{AspectDefinition, CalculationReferenceData, ChartObject, HouseSystem};
use crate::domain::{
    AstrologyProfile, CalculationProfileSnapshot, CandidateBirth, CandidateRequest,
    CandidateSelection, CivilInterval, CivilPrecision,
};
use crate::shared::error::RuntimeError;
use async_trait::async_trait;
use chrono::{DateTime, Duration, TimeZone, Timelike, Utc};
use chrono_tz::Tz;

#[derive(Debug, Clone)]
pub struct ResolvedCivilPrecision {
    pub exact_utc: Option<DateTime<Utc>>,
    pub civil_window: Option<CivilInterval>,
    pub utc_window: Option<(DateTime<Utc>, DateTime<Utc>)>,
    pub timezone: Option<String>,
}

pub struct PreparedBirthCandidate {
    pub request: CandidateRequest<CandidateBirth>,
    pub precision: ResolvedCivilPrecision,
    pub profile: CalculationProfileSnapshot,
}

#[derive(Debug, Clone)]
pub struct LinkedChartIdentity {
    pub chart_calculation_id: i32,
    pub astrology_profile: AstrologyProfile,
    pub reference_version_id: i32,
}

#[async_trait]
pub trait CandidateChartReader: Send + Sync {
    async fn linked_chart_identity(&self, id: i32) -> Result<LinkedChartIdentity, RuntimeError>;
}

pub struct PreparedLinkedCandidate<T> {
    pub request: CandidateRequest<T>,
    pub linked_chart: LinkedChartIdentity,
    pub profile: CalculationProfileSnapshot,
}

/// Contrôle commun aux faits calculés, relus et projetés.
pub fn validate_candidate_facts(
    facts: &crate::domain::CalculatedChartFacts,
    profile: &CalculationProfileSnapshot,
) -> Result<Vec<crate::astrology::rulership::HouseRuler>, RuntimeError> {
    use std::collections::HashSet;
    let invalid = || RuntimeError::InvalidRuntimeTable("invalid candidate geometry".into());
    let ids: HashSet<_> = facts.positions.iter().map(|p| p.chart_object_id).collect();
    if ids.len() != facts.positions.len()
        || ids.len() != profile.profile.body_types.len()
        || profile
            .profile
            .body_types
            .keys()
            .any(|id| !ids.contains(id))
        || profile.angle_objects.values().any(|id| !ids.contains(id))
    {
        return Err(invalid());
    }
    let rulers = crate::astrology::rulership::house_rulers(&facts.house_cusps, profile)?;
    for position in &facts.positions {
        let house_number = crate::astrology::house_geometry::house_number_from_cusps(
            position.longitude_deg,
            &facts.house_cusps,
        )
        .ok_or_else(invalid)?;
        let cusp = facts
            .house_cusps
            .iter()
            .find(|cusp| cusp.house_number == house_number)
            .ok_or_else(invalid)?;
        let sign = profile
            .signs
            .get(
                (crate::astrology::zodiac::zodiac_slot_for_longitude(position.longitude_deg) - 1)
                    as usize,
            )
            .ok_or_else(invalid)?;
        if !position.matches_calculation_profile(profile)
            || position.house_number != Some(house_number)
            || position.house_id != Some(cusp.house_id)
            || position.sign_id != sign.id
            || position.sign_code != sign.code
            || !(0.0..360.0).contains(&position.longitude_deg)
            || position.latitude_deg.is_some_and(|v| !v.is_finite())
            || position
                .apparent_speed_deg_per_day
                .is_some_and(|v| !v.is_finite())
            || position.altitude_deg.is_some_and(|v| !v.is_finite())
        {
            return Err(invalid());
        }
    }
    crate::astrology::aspects::validate_natal_aspect_facts(
        &facts.positions,
        &facts.aspects,
        profile,
    )?;
    Ok(rulers)
}

pub fn validate_candidate_systems(
    facts: &crate::domain::CalculatedChartFacts,
    input: &crate::domain::NatalChartInput,
) -> Result<(), RuntimeError> {
    if facts.positions.iter().any(|p| {
        p.zodiacal_reference_system_id != input.zodiacal_reference_system_id
            || p.coordinate_reference_system_id != input.coordinate_reference_system_id
    }) {
        return Err(RuntimeError::InvalidRuntimeTable(
            "candidate reference system mismatch".into(),
        ));
    }
    Ok(())
}

/// Relit un thème lié après contrôle de sa provenance et de sa portée technique.
pub async fn load_validated_linked_candidate<C, R, E>(
    charts: &C,
    references: &R,
    engine: std::sync::Arc<E>,
    id: i32,
    selection: &CandidateSelection,
    options: &crate::domain::RuntimeOptions,
    client_scope: &str,
) -> Result<crate::application::ports::StoredCandidateChart, RuntimeError>
where
    C: CandidateChartReader + crate::application::ports::CandidateChartStore,
    R: CalculationProfileReader + NatalReferenceStore,
    E: crate::astrology::ephemeris::EphemerisEngine + Send + Sync + 'static,
{
    if id <= 0 || client_scope.trim().is_empty() {
        return Err(invalid_input("invalid linked chart scope or id"));
    }
    validate_selection(selection)?;
    let linked = charts.linked_chart_identity(id).await?;
    if linked.chart_calculation_id != id
        || linked.astrology_profile != selection.astrology_profile
        || linked.reference_version_id != selection.reference_version_id
    {
        return Err(invalid_input("linked chart profile or revision mismatch"));
    }
    let profile = load_calculation_profile(
        references,
        selection.reference_version_id,
        selection.astrology_profile.code(),
    )
    .await?;
    let objects = references
        .active_chart_objects(selection.reference_version_id)
        .await?;
    let mut tx = charts.begin().await?;
    let chart = charts
        .read_candidate_in_tx(&mut tx, id)
        .await?
        .ok_or_else(|| invalid_input("compatible linked chart not found"))?;
    verify_candidate_async(&chart, &profile, &objects, engine, options, client_scope).await?;
    charts.commit(tx).await?;
    Ok(chart)
}

pub(crate) fn invalid_input(message: &str) -> RuntimeError {
    RuntimeError::InvalidEngineRequest(message.into())
}

pub(crate) fn validate_selection(selection: &CandidateSelection) -> Result<(), RuntimeError> {
    if selection.reference_version_id <= 0
        || selection
            .interpretation_profile_code
            .as_ref()
            .is_some_and(|s| s.trim().is_empty())
        || selection
            .predictive_profile_code
            .as_ref()
            .is_some_and(|s| s.trim().is_empty())
    {
        return Err(invalid_input("invalid candidate profile selection"));
    }
    Ok(())
}

pub(crate) fn resolve_civil_time(
    local: chrono::NaiveDateTime,
    zone: &str,
    offset: Option<i32>,
) -> Result<DateTime<Utc>, RuntimeError> {
    let tz: Tz = zone
        .parse()
        .map_err(|_| invalid_input("invalid civil timezone"))?;
    crate::shared::time::resolve_local(tz, local, offset)
        .ok_or_else(|| invalid_input("invalid, ambiguous or inconsistent civil time"))
}

pub(crate) fn validate_zone(
    zone: Option<&str>,
    date: chrono::NaiveDate,
) -> Result<(), RuntimeError> {
    if let Some(zone) = zone {
        let tz: Tz = zone
            .parse()
            .map_err(|_| invalid_input("invalid civil timezone"))?;
        crate::shared::time::civil_day_bounds(tz, date)
            .ok_or_else(|| invalid_input("nonexistent civil date"))?;
    }
    Ok(())
}

fn resolve_window(
    zone: Option<&str>,
    date: chrono::NaiveDate,
    window: &CivilInterval,
    whole_day: bool,
) -> Result<Option<(DateTime<Utc>, DateTime<Utc>)>, RuntimeError> {
    let Some(zone) = zone else { return Ok(None) };
    let tz: Tz = zone
        .parse()
        .map_err(|_| invalid_input("invalid civil timezone"))?;
    if whole_day {
        return crate::shared::time::civil_day_bounds(tz, date)
            .map(Some)
            .ok_or_else(|| invalid_input("nonexistent civil date"));
    }
    let start = tz.from_local_datetime(&window.start).earliest();
    let end = tz.from_local_datetime(&window.end).latest();
    start
        .zip(end)
        .filter(|(start, end)| start < end)
        .map(|(start, end)| Some((start.with_timezone(&Utc), end.with_timezone(&Utc))))
        .ok_or_else(|| invalid_input("invalid or ambiguous civil interval boundaries"))
}

pub fn resolve_candidate_birth(
    birth: &CandidateBirth,
    max_civil_window_seconds: impl Into<Option<i32>>,
) -> Result<ResolvedCivilPrecision, RuntimeError> {
    let max_civil_window_seconds = max_civil_window_seconds.into();
    let systems = &birth.systems;
    crate::astrology::validation::validate_system_codes(
        &systems.zodiacal_reference_system,
        &systems.coordinate_reference_system,
        &systems.house_system,
    )?;
    if let Some(location) = &birth.location {
        crate::astrology::validation::validate_location(
            location.latitude_deg,
            location.longitude_deg,
        )?;
    }
    let start = birth
        .date
        .and_hms_opt(0, 0, 0)
        .ok_or_else(|| invalid_input("invalid date"))?;
    let day = || -> Result<CivilInterval, RuntimeError> {
        let end = start
            .checked_add_signed(Duration::days(1))
            .ok_or_else(|| invalid_input("date out of range"))?;
        Ok(CivilInterval { start, end })
    };
    match &birth.precision {
        CivilPrecision::Exact {
            time,
            timezone,
            utc_offset_seconds,
        } => {
            if time.nanosecond() != 0 {
                return Err(invalid_input("time must use whole seconds"));
            }
            let exact =
                resolve_civil_time(birth.date.and_time(*time), timezone, *utc_offset_seconds)?;
            Ok(ResolvedCivilPrecision {
                exact_utc: Some(exact),
                civil_window: None,
                utc_window: None,
                timezone: Some(timezone.clone()),
            })
        }
        CivilPrecision::Approximate {
            time,
            timezone,
            utc_offset_seconds,
            interval,
        } => {
            validate_zone(timezone.as_deref(), birth.date)?;
            if time.nanosecond() != 0 {
                return Err(invalid_input("time must use whole seconds"));
            }
            let declared = birth.date.and_time(*time);
            match timezone {
                Some(zone) => {
                    resolve_civil_time(declared, zone, *utc_offset_seconds)?;
                }
                None if utc_offset_seconds.is_some() => {
                    return Err(invalid_input("offset requires timezone"))
                }
                None => {}
            }
            let window = match interval {
                Some(window) => window.clone(),
                None => day()?,
            };
            if window.start.nanosecond() != 0
                || window.end.nanosecond() != 0
                || window.end <= window.start
                || max_civil_window_seconds.is_some_and(|limit| {
                    limit <= 0 || window.end - window.start > Duration::seconds(i64::from(limit))
                })
                || declared < window.start
                || declared >= window.end
            {
                return Err(invalid_input("invalid approximate civil interval"));
            }
            let utc_window =
                resolve_window(timezone.as_deref(), birth.date, &window, interval.is_none())?;
            Ok(ResolvedCivilPrecision {
                exact_utc: None,
                civil_window: Some(window),
                utc_window,
                timezone: timezone.clone(),
            })
        }
        CivilPrecision::Unknown { timezone } => {
            validate_zone(timezone.as_deref(), birth.date)?;
            let window = day()?;
            let utc_window = resolve_window(timezone.as_deref(), birth.date, &window, true)?;
            Ok(ResolvedCivilPrecision {
                exact_utc: None,
                civil_window: Some(window),
                utc_window,
                timezone: timezone.clone(),
            })
        }
    }
}

pub async fn prepare_birth_candidate<R: CalculationProfileReader + ?Sized>(
    repository: &R,
    request: &CandidateRequest<CandidateBirth>,
) -> Result<PreparedBirthCandidate, RuntimeError> {
    validate_selection(&request.selection)?;
    let profile = load_calculation_profile(
        repository,
        request.selection.reference_version_id,
        request.selection.astrology_profile.code(),
    )
    .await?;
    let precision =
        resolve_candidate_birth(&request.input, profile.profile.max_civil_window_seconds)?;
    Ok(PreparedBirthCandidate {
        request: request.clone(),
        precision,
        profile,
    })
}

pub async fn prepare_linked_candidate<R, C, T>(
    repository: &R,
    charts: &C,
    request: &CandidateRequest<T>,
    chart_id: i32,
) -> Result<PreparedLinkedCandidate<T>, RuntimeError>
where
    R: CalculationProfileReader + ?Sized,
    C: CandidateChartReader + ?Sized,
    T: Clone,
{
    validate_selection(&request.selection)?;
    if chart_id <= 0 {
        return Err(invalid_input("invalid linked chart id"));
    }
    let linked_chart = charts.linked_chart_identity(chart_id).await?;
    if linked_chart.chart_calculation_id != chart_id
        || linked_chart.astrology_profile != request.selection.astrology_profile
        || linked_chart.reference_version_id != request.selection.reference_version_id
    {
        return Err(invalid_input("linked chart profile or revision mismatch"));
    }
    let profile = load_calculation_profile(
        repository,
        request.selection.reference_version_id,
        request.selection.astrology_profile.code(),
    )
    .await?;
    Ok(PreparedLinkedCandidate {
        request: request.clone(),
        linked_chart,
        profile,
    })
}

pub struct ChartContextData {
    pub reference_version_id: i32,
    pub chart_objects: Vec<ChartObject>,
    pub aspect_definitions: Vec<AspectDefinition>,
    pub house_system: HouseSystem,
    pub references: CalculationReferenceData,
}

pub async fn load_chart_context<R>(
    repository: &R,
    reference_version_id: i32,
    house_system_id: i32,
) -> Result<ChartContextData, RuntimeError>
where
    R: NatalReferenceStore + ReferenceSystemResolver + ?Sized,
{
    Ok(ChartContextData {
        reference_version_id,
        chart_objects: repository
            .active_chart_objects(reference_version_id)
            .await?,
        aspect_definitions: repository.aspect_definitions().await?,
        house_system: repository.house_system(house_system_id).await?,
        references: load_calculation_reference_data(repository).await?,
    })
}

pub async fn load_default_chart_context<R>(
    repository: &R,
    house_system_id: i32,
) -> Result<ChartContextData, RuntimeError>
where
    R: NatalReferenceStore + ReferenceSystemResolver + ReferenceVersionProvider + ?Sized,
{
    let reference_version_id = repository.default_reference_version_id().await?;
    load_chart_context(repository, reference_version_id, house_system_id).await
}

use crate::domain::{NatalChartInput, RuntimeOptions};
use sha2::{Digest, Sha256};

/// Sonde les fichiers effectivement employés et empreinte leur contenu.
pub fn candidate_provenance<E: crate::astrology::ephemeris::EphemerisEngine + ?Sized>(
    engine: &E,
    input: &NatalChartInput,
    objects: &[crate::domain::ChartObject],
    profile: crate::domain::AstrologyProfile,
    precision: crate::domain::CivilPrecision,
) -> Result<crate::application::ports::CandidateFactProvenance, RuntimeError> {
    use crate::application::ports::{CandidateFactProvenance, CandidateSourceIdentity};
    let mut bodies: Vec<_> = objects.iter().filter_map(|object| object.swe_id).collect();
    bodies.sort_unstable();
    bodies.dedup();
    let samples = engine.geocentric_samples(input.birth_datetime_utc, &bodies)?;
    let mut digests: std::collections::HashMap<std::path::PathBuf, String> =
        std::collections::HashMap::new();
    let sources = samples
        .positions
        .iter()
        .map(|sample| {
            let digest = match digests.get(&sample.source_file) {
                Some(digest) => digest.clone(),
                None => {
                    let bytes = std::fs::read(&sample.source_file).map_err(|error| {
                        RuntimeError::EphemerisUnavailable(format!(
                            "cannot verify Swiss source: {error}"
                        ))
                    })?;
                    let digest = hex::encode(Sha256::digest(bytes));
                    digests.insert(sample.source_file.clone(), digest.clone());
                    digest
                }
            };
            let name = sample
                .source_file
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(|| {
                    RuntimeError::EphemerisUnavailable("invalid Swiss source name".into())
                })?;
            Ok(CandidateSourceIdentity {
                body: sample.body,
                file_name: name.into(),
                content_sha256: digest,
                coverage_tt: sample.coverage_tt,
                denum: sample.denum,
            })
        })
        .collect::<Result<Vec<_>, RuntimeError>>()?;
    if sources.is_empty() || sources.len() != bodies.len() {
        return Err(RuntimeError::EphemerisUnavailable(
            "incomplete Swiss sources".into(),
        ));
    }
    Ok(CandidateFactProvenance {
        astrology_profile: profile,
        civil_precision: precision,
        time_model: "swiss_utc_to_jd_tt_ut1".into(),
        tzdb_version: chrono_tz::IANA_TZDB_VERSION.into(),
        jd_tt: samples.jd_tt,
        jd_ut1: samples.jd_ut1,
        sources,
    })
}

/// Vérifie les faits avant tout retour, y compris lorsque la projection existe déjà.
pub fn validate_candidate_identity<E: crate::astrology::ephemeris::EphemerisEngine>(
    chart: &crate::application::ports::StoredCandidateChart,
    profile: &crate::domain::CalculationProfileSnapshot,
    objects: &[crate::domain::ChartObject],
    engine: &E,
    options: &crate::domain::RuntimeOptions,
    client_scope: &str,
) -> Result<(), crate::shared::error::RuntimeError> {
    use crate::application::ports::CalculationStatus;
    use crate::shared::error::RuntimeError;
    let invalid = || RuntimeError::InvalidEngineRequest("stale or incompatible natal chart".into());
    if chart.status != CalculationStatus::Completed
        || chart.identity.calculation_profile_version_id != profile.profile.id
        || chart.input.reference_version_id != profile.profile.reference_version_id
        || chart.identity.provenance.astrology_profile.code() != profile.profile.code
        || chart.options.engine_version != options.engine_version
        || chart.options.ephemeris_version != options.ephemeris_version
        || chart.facts.house_cusps.len() != 12
    {
        return Err(invalid());
    }
    validate_candidate_facts(&chart.facts, profile)?;
    validate_candidate_systems(&chart.facts, &chart.input)?;
    let provenance = candidate_provenance(
        engine,
        &chart.input,
        objects,
        chart.identity.provenance.astrology_profile,
        chart.identity.provenance.civil_precision.clone(),
    )?;
    let current = crate::application::ports::CandidateFactIdentity {
        calculation_profile_version_id: profile.profile.id,
        projection_reference_version_id: chart.identity.projection_reference_version_id,
        provenance,
    };
    if serde_json::to_value(&current.provenance)?
        != serde_json::to_value(&chart.identity.provenance)?
    {
        return Err(invalid());
    }
    let (hash, _) = crate::shared::idempotency::candidate_fact_key(
        &chart.input,
        &current,
        &profile.version,
        options,
        client_scope,
        None,
    )?;
    if hash != chart.input_hash {
        return Err(invalid());
    }
    Ok(())
}

/// Exécute les accès natifs et les lectures de fichiers hors du réacteur Tokio.
pub async fn verify_candidate_async<E>(
    chart: &crate::application::ports::StoredCandidateChart,
    profile: &crate::domain::CalculationProfileSnapshot,
    objects: &[crate::domain::ChartObject],
    engine: std::sync::Arc<E>,
    options: &RuntimeOptions,
    scope: &str,
) -> Result<(), RuntimeError>
where
    E: crate::astrology::ephemeris::EphemerisEngine + Send + Sync + 'static,
{
    let (chart, profile, objects, options, scope) = (
        chart.clone(),
        profile.clone(),
        objects.to_vec(),
        options.clone(),
        scope.to_owned(),
    );
    tokio::task::spawn_blocking(move || {
        validate_candidate_identity(&chart, &profile, &objects, &*engine, &options, &scope)
    })
    .await
    .map_err(|error| RuntimeError::Ephemeris(format!("source check task failed: {error}")))?
}

pub async fn candidate_provenance_async<E>(
    engine: std::sync::Arc<E>,
    input: &NatalChartInput,
    objects: &[crate::domain::ChartObject],
    profile: crate::domain::AstrologyProfile,
    precision: crate::domain::CivilPrecision,
) -> Result<crate::application::ports::CandidateFactProvenance, RuntimeError>
where
    E: crate::astrology::ephemeris::EphemerisEngine + Send + Sync + 'static,
{
    let (input, objects) = (input.clone(), objects.to_vec());
    tokio::task::spawn_blocking(move || {
        candidate_provenance(&*engine, &input, &objects, profile, precision)
    })
    .await
    .map_err(|error| RuntimeError::Ephemeris(format!("source check task failed: {error}")))?
}
