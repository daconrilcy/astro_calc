//! Validation, bounded observation and final rendering of persisted progress.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{
    invariant, WindowError, WindowIdentity, WindowPrepared, WindowProduct, WindowSnapshot,
    WindowState,
};
use crate::application::window_calculation::WindowResponse;
use crate::astrology::ephemeris::EphemerisEngine;
use crate::astrology::uncertainty::{WindowAccumulator, WindowSummary};
use crate::domain::{CandidateBirth, CandidateRequest};
use crate::shared::time::UtcSecondWindow;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Progress {
    pub(super) window: UtcSecondWindow,
    pub(super) accumulator: WindowAccumulator,
    digest: String,
}

impl Progress {
    fn digest(&self) -> String {
        let mut content = json!([self.window, self.accumulator]);
        normalize_numbers(&mut content);
        super::hash_window_credential("window-progress", &content.to_string())
    }
}

fn normalize_numbers(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Number(number) => {
            if let Some(number) = number.as_f64() {
                if let Some(normalized) =
                    serde_json::Number::from_f64(if number == 0.0 { 0.0 } else { number })
                {
                    *value = serde_json::Value::Number(normalized);
                }
            }
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(normalize_numbers),
        serde_json::Value::Object(items) => items.values_mut().for_each(normalize_numbers),
        _ => {}
    }
}

pub(super) fn check_state(snapshot: &WindowSnapshot) -> Result<(), WindowError> {
    match snapshot.state {
        WindowState::Expired => Err(WindowError::Expired),
        WindowState::Invalidated => Err(WindowError::VersionChanged),
        _ => Ok(()),
    }
}

pub(super) fn restore_progress(
    snapshot: &WindowSnapshot,
    window: &UtcSecondWindow,
    prepared: &WindowPrepared,
    local: bool,
) -> Result<Progress, WindowError> {
    let progress = match snapshot.aggregate.as_ref() {
        Some(value) => Progress::deserialize(value).map_err(|_| invariant())?,
        None if snapshot.cursor == 0 && snapshot.state == WindowState::Received => Progress {
            window: window.clone(),
            accumulator: WindowAccumulator::default(),
            digest: String::new(),
        },
        None => return Err(invariant()),
    };
    let cursor = u64::try_from(snapshot.cursor).map_err(|_| invariant())?;
    if (snapshot.aggregate.is_some() && progress.digest != progress.digest())
        || &progress.window != window
        || cursor != progress.accumulator.observed_seconds()
        || cursor > window.total_seconds()
        || (snapshot.state == WindowState::Completed) != (cursor == window.total_seconds())
        || expected_spans(window, cursor) != progress.accumulator.spans()
    {
        return Err(invariant());
    }
    progress
        .accumulator
        .validate_context(prepared.calculation.profile(), local)
        .map_err(|_| invariant())?;
    Ok(progress)
}

fn expected_spans(window: &UtcSecondWindow, mut count: u64) -> Vec<(i64, i64)> {
    let mut spans = Vec::new();
    for segment in window.segments() {
        let length = (segment.end.timestamp() - segment.start.timestamp()) as u64;
        let taken = count.min(length);
        if taken != 0 {
            spans.push((
                segment.start.timestamp(),
                segment.start.timestamp() + taken as i64 - 1,
            ));
        }
        count -= taken;
    }
    spans
}

mod parallel;

pub(super) fn observe_block<E: EphemerisEngine + Sync>(
    mut progress: Progress,
    prepared: &WindowPrepared,
    engine: &E,
    cancelled: &AtomicBool,
    closed: &AtomicBool,
    deadline: Instant,
    block_deadline: Instant,
    max_block_seconds: u64,
) -> Result<Progress, WindowError> {
    let start = progress.accumulator.observed_seconds();
    let total = progress.window.total_seconds();
    if engine.parallel_window_observations() {
        parallel::observe(
            &mut progress.accumulator,
            prepared,
            engine,
            parallel::Limits {
                cancelled,
                closed,
                deadline,
                block_deadline,
                start,
            },
            max_block_seconds,
            total,
        )?;
    } else {
        while progress.accumulator.observed_seconds() < total {
            if cancelled.load(Ordering::Acquire) || closed.load(Ordering::Acquire) {
                return Err(WindowError::Closed);
            }
            if Instant::now() >= deadline {
                return Err(WindowError::Timeout);
            }
            let cursor = progress.accumulator.observed_seconds();
            if cursor - start >= max_block_seconds
                || (cursor > start && Instant::now() >= block_deadline)
            {
                break;
            }
            prepared
                .calculation
                .observe_second(engine, cursor, &mut progress.accumulator)
                .map_err(classify_runtime)?;
        }
    }
    if progress.accumulator.observed_seconds() == start {
        return Err(invariant());
    }
    progress.digest = progress.digest();
    Ok(progress)
}

pub(super) fn render_complete(
    progress: Progress,
    prepared: &WindowPrepared,
    request: &CandidateRequest<CandidateBirth>,
    product: WindowProduct,
    identity: &WindowIdentity,
) -> Result<WindowResponse, WindowError> {
    if progress.accumulator.observed_seconds() != progress.window.total_seconds() {
        return Err(invariant());
    }
    let summary: WindowSummary = progress.accumulator.finish().map_err(|_| invariant())?;
    let civil = crate::application::chart_context::resolve_candidate_birth(
        &request.input,
        prepared
            .calculation
            .profile()
            .profile
            .max_civil_window_seconds,
    )
    .map_err(classify_runtime)?;
    let simplified = if product == WindowProduct::Simplified {
        let orb = prepared.cusp_warning_orb_deg.ok_or_else(invariant)?;
        Some(
            prepared
                .calculation
                .present_simplified(&summary, orb)
                .map_err(classify_runtime)?,
        )
    } else {
        None
    };
    Ok(WindowResponse::Complete {
        result: json!({
            "window": progress.window,
            "precision": request.input.precision,
            "civil_window": civil.civil_window,
            "timezone": civil.timezone,
            "resolution_seconds": 1,
            "historical_limits": {
                "tzdb_version": chrono_tz::IANA_TZDB_VERSION,
                "note": "Historical civil offsets follow the embedded tzdb conventions."
            },
            "versions": identity.versions,
            "provenance": identity.provenance,
            "facts": summary,
            "simplified": simplified,
        }),
    })
}

pub(super) fn validate_window_input(
    request: &CandidateRequest<CandidateBirth>,
) -> Result<(), WindowError> {
    use crate::application::chart_context::{
        resolve_candidate_birth, resolve_civil_time, validate_selection, validate_zone,
    };
    use crate::application::window_calculation::WindowInvalidCause as Cause;
    use crate::astrology::validation::{validate_location, validate_system_codes};
    use crate::domain::CivilPrecision;
    validate_selection(&request.selection).map_err(|_| WindowError::Invalid(Cause::Selection))?;
    let systems = &request.input.systems;
    validate_system_codes(
        &systems.zodiacal_reference_system,
        &systems.coordinate_reference_system,
        &systems.house_system,
    )
    .map_err(|_| WindowError::Invalid(Cause::System))?;
    if let Some(location) = &request.input.location {
        validate_location(location.latitude_deg, location.longitude_deg)
            .map_err(|_| WindowError::Invalid(Cause::Location))?;
    }
    match &request.input.precision {
        CivilPrecision::Approximate {
            time,
            timezone,
            utc_offset_seconds,
            ..
        } => {
            validate_zone(timezone.as_deref(), request.input.date)
                .map_err(|_| WindowError::Invalid(Cause::Timezone))?;
            if let Some(zone) = timezone {
                resolve_civil_time(
                    request.input.date.and_time(*time),
                    zone,
                    *utc_offset_seconds,
                )
                .map_err(|_| WindowError::Invalid(Cause::Timezone))?;
            } else if utc_offset_seconds.is_some() {
                return Err(WindowError::Invalid(Cause::Timezone));
            }
        }
        CivilPrecision::Unknown { timezone } => {
            validate_zone(timezone.as_deref(), request.input.date)
                .map_err(|_| WindowError::Invalid(Cause::Timezone))?;
        }
        CivilPrecision::Exact { .. } => return Err(WindowError::Invalid(Cause::Interval)),
    }
    resolve_candidate_birth(&request.input, None)
        .map_err(|_| WindowError::Invalid(Cause::Interval))?;
    Ok(())
}

pub(super) fn classify_runtime(error: crate::shared::error::RuntimeError) -> WindowError {
    match error {
        crate::shared::error::RuntimeError::InvalidEngineRequest(_) => {
            WindowError::Invalid(super::WindowInvalidCause::Interval)
        }
        crate::shared::error::RuntimeError::InvalidHouseGeometry(_) => {
            WindowError::Invalid(super::WindowInvalidCause::Geometry)
        }
        crate::shared::error::RuntimeError::EphemerisCoverage(_) => {
            WindowError::Invalid(super::WindowInvalidCause::Coverage)
        }
        crate::shared::error::RuntimeError::EphemerisUnavailable(_) => {
            WindowError::SourceUnavailable
        }
        crate::shared::error::RuntimeError::Database(_)
        | crate::shared::error::RuntimeError::InvalidRuntimeTable(_) => WindowError::Unavailable,
        _ => WindowError::Internal(error),
    }
}

pub(super) fn classify_preparation(
    error: crate::application::ports::WindowPreparationError,
) -> WindowError {
    use crate::application::ports::WindowPreparationError as E;
    match error {
        E::Saturated => WindowError::GlobalQuota,
        E::TaskFailed => WindowError::TaskUnavailable,
        E::Runtime(
            crate::shared::error::RuntimeError::Database(_)
            | crate::shared::error::RuntimeError::InvalidRuntimeTable(_),
        ) => WindowError::ReferencesUnavailable,
        E::Runtime(error) => classify_runtime(error),
    }
}
