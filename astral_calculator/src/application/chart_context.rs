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
use chrono::{DateTime, Duration, Timelike, Utc};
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

fn invalid_input(message: &str) -> RuntimeError {
    RuntimeError::InvalidEngineRequest(message.into())
}

fn validate_selection(selection: &CandidateSelection) -> Result<(), RuntimeError> {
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

fn resolve_civil_time(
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

fn validate_zone(zone: Option<&str>, date: chrono::NaiveDate) -> Result<(), RuntimeError> {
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
    let start = crate::shared::time::resolve_local(tz, window.start, None);
    let end = crate::shared::time::resolve_local(tz, window.end, None);
    match (start, end) {
        (Some(start), Some(end)) if start < end => Ok(Some((start, end))),
        _ => Err(invalid_input(
            "invalid or ambiguous civil interval boundaries",
        )),
    }
}

pub fn resolve_candidate_birth(
    birth: &CandidateBirth,
    max_civil_window_seconds: i32,
) -> Result<ResolvedCivilPrecision, RuntimeError> {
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
                || max_civil_window_seconds <= 0
                || window.end - window.start
                    > Duration::seconds(i64::from(max_civil_window_seconds))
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
