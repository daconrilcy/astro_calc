//! Module astral_calculator\src\shared\time.rs du moteur astral_calculator.

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, TimeZone, Timelike, Utc};
use chrono_tz::Tz;

pub(crate) fn normalize_rfc3339_utc(raw: &str) -> Result<String, String> {
    DateTime::parse_from_rfc3339(raw)
        .map(|value| value.with_timezone(&Utc).to_rfc3339())
        .map_err(|err| format!("invalid RFC3339 UTC field: {err}"))
}

pub(crate) fn parse_rfc3339(raw: &str) -> Result<DateTime<FixedOffset>, String> {
    DateTime::parse_from_rfc3339(raw).map_err(|err| format!("invalid RFC3339 field: {err}"))
}

pub(crate) fn require_canonical_utc_offset(raw: &str, error_code: &str) -> Result<(), String> {
    let parsed = DateTime::parse_from_rfc3339(raw).map_err(|_| error_code.to_string())?;
    if parsed.with_timezone(&Utc).to_rfc3339() != raw {
        return Err(error_code.to_string());
    }
    Ok(())
}

pub(crate) fn local_to_utc(
    tz: Tz,
    local: NaiveDateTime,
    error_code: &str,
) -> Result<String, String> {
    resolve_local(tz, local, None)
        .ok_or_else(|| error_code.to_string())
        .map(|value| value.to_rfc3339())
}

/// Resolve a civil instant without silently choosing a side of a clock change.
pub(crate) fn resolve_local(
    tz: Tz,
    local: NaiveDateTime,
    offset: Option<i32>,
) -> Option<DateTime<Utc>> {
    use chrono::Offset;
    if local.nanosecond() != 0 {
        return None;
    }
    let matches = |dt: &DateTime<Tz>| {
        offset.is_none_or(|seconds| dt.offset().fix().local_minus_utc() == seconds)
    };
    match tz.from_local_datetime(&local) {
        chrono::LocalResult::Single(dt) if matches(&dt) => Some(dt.with_timezone(&Utc)),
        chrono::LocalResult::Ambiguous(a, _) if offset.is_some() && matches(&a) => {
            Some(a.with_timezone(&Utc))
        }
        chrono::LocalResult::Ambiguous(_, b) if offset.is_some() && matches(&b) => {
            Some(b.with_timezone(&Utc))
        }
        _ => None,
    }
}

/// Find the first instant of a civil date, including midnight transitions.
fn civil_date_start(tz: Tz, date: NaiveDate) -> Option<DateTime<Utc>> {
    let midnight = date.and_hms_opt(0, 0, 0)?;
    for second in 0..86400 {
        let local = midnight.checked_add_signed(chrono::Duration::seconds(second))?;
        match tz.from_local_datetime(&local) {
            chrono::LocalResult::Single(dt) => return Some(dt.with_timezone(&Utc)),
            chrono::LocalResult::Ambiguous(a, b) => return Some(a.min(b).with_timezone(&Utc)),
            chrono::LocalResult::None => {}
        }
    }
    None
}

/// Return half-open UTC boundaries for a civil date. A skipped date is invalid.
pub(crate) fn civil_day_bounds(tz: Tz, date: NaiveDate) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
    let start = civil_date_start(tz, date)?;
    let mut next = date.succ_opt()?;
    loop {
        if let Some(end) = civil_date_start(tz, next) {
            return Some((start, end));
        }
        next = next.succ_opt()?;
    }
}

/// Reason for a boundary on the whole-second UTC grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowBoundaryReason {
    ExactInstant,
    CivilDayStart,
    CivilDayEnd,
    ExplicitStart,
    ExplicitEnd,
    ZoneTransition,
    WorldUnion,
}

/// A half-open interval of admissible UTC seconds.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct UtcSecondSegment {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub start_reason: WindowBoundaryReason,
    pub end_reason: WindowBoundaryReason,
}

/// Sorted, disjoint, nonadjacent segments. Deserialization checks these invariants.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "Vec<UtcSecondSegment>", into = "Vec<UtcSecondSegment>")]
pub struct UtcSecondWindow {
    segments: Vec<UtcSecondSegment>,
}

impl TryFrom<Vec<UtcSecondSegment>> for UtcSecondWindow {
    type Error = String;

    fn try_from(segments: Vec<UtcSecondSegment>) -> Result<Self, Self::Error> {
        let valid_segment = |segment: &UtcSecondSegment| {
            segment.start < segment.end
                && segment.start.timestamp_subsec_nanos() == 0
                && segment.end.timestamp_subsec_nanos() == 0
        };
        if segments.is_empty()
            || !segments.iter().all(valid_segment)
            || segments.windows(2).any(|pair| pair[0].end >= pair[1].start)
        {
            return Err("invalid UTC second segments".into());
        }
        Ok(Self { segments })
    }
}

impl From<UtcSecondWindow> for Vec<UtcSecondSegment> {
    fn from(window: UtcSecondWindow) -> Self {
        window.segments
    }
}

impl UtcSecondWindow {
    pub fn exact(instant: DateTime<Utc>) -> Result<Self, String> {
        let end = instant
            .checked_add_signed(chrono::Duration::seconds(1))
            .ok_or("UTC instant out of range")?;
        vec![UtcSecondSegment {
            start: instant,
            end,
            start_reason: WindowBoundaryReason::ExactInstant,
            end_reason: WindowBoundaryReason::ExactInstant,
        }]
        .try_into()
    }

    pub fn segments(&self) -> &[UtcSecondSegment] {
        &self.segments
    }

    pub fn total_seconds(&self) -> u64 {
        self.segments
            .iter()
            .map(|s| (s.end.timestamp() - s.start.timestamp()) as u64)
            .sum()
    }

    /// The cursor counts admissible seconds, excluding gaps between segments.
    pub fn seconds_from(
        &self,
        cursor: u64,
    ) -> Result<impl Iterator<Item = DateTime<Utc>> + '_, String> {
        if cursor > self.total_seconds() {
            return Err("UTC second cursor out of range".into());
        }
        let mut skip = cursor;
        Ok(self.segments.iter().flat_map(move |segment| {
            let length = (segment.end.timestamp() - segment.start.timestamp()) as u64;
            let offset = skip.min(length);
            skip -= offset;
            let start = segment.start.timestamp() + offset as i64;
            (start..segment.end.timestamp()).filter_map(|second| {
                DateTime::from_timestamp(second, 0).map(|instant| instant.with_timezone(&Utc))
            })
        }))
    }
}

/// Resolve the exact union on the UTC second grid. A missing zone means every
/// zone in the embedded chrono-tz database. Already-covered seconds are skipped.
pub fn resolve_civil_window(
    start: NaiveDateTime,
    end: NaiveDateTime,
    timezone: Option<Tz>,
    reason: WindowBoundaryReason,
    max_civil_window_seconds: i32,
) -> Result<UtcSecondWindow, String> {
    use chrono::Duration;
    if start >= end
        || max_civil_window_seconds <= 0
        || end - start > Duration::seconds(i64::from(max_civil_window_seconds))
        || start.nanosecond() != 0
        || end.nanosecond() != 0
    {
        return Err("invalid civil interval".into());
    }
    let merged = astral_time_window::civil::civil_ranges(start, end, timezone)
        .ok_or("civil interval out of range")?;
    let (start_reason, end_reason) = match reason {
        WindowBoundaryReason::CivilDayStart => (
            WindowBoundaryReason::CivilDayStart,
            WindowBoundaryReason::CivilDayEnd,
        ),
        WindowBoundaryReason::ExplicitStart => (
            WindowBoundaryReason::ExplicitStart,
            WindowBoundaryReason::ExplicitEnd,
        ),
        _ => return Err("invalid civil interval reason".into()),
    };
    let segments = merged
        .into_iter()
        .map(|(lo, hi)| {
            let boundary = |second: i64, civil: NaiveDateTime, normal| {
                let utc = DateTime::from_timestamp(second, 0)?;
                let matches = match timezone {
                    Some(zone) => {
                        astral_time_window::civil::local_from_utc(zone, utc) == Some(civil)
                    }
                    None => return Some(WindowBoundaryReason::WorldUnion),
                };
                Some(if matches {
                    normal
                } else {
                    WindowBoundaryReason::ZoneTransition
                })
            };
            let start_reason =
                boundary(lo, start, start_reason).ok_or("UTC boundary out of range")?;
            // The final included second determines whether the civil end was reached.
            let end_reason = boundary(hi - 1, end - Duration::seconds(1), end_reason)
                .ok_or("UTC boundary out of range")?;
            Ok(UtcSecondSegment {
                start: DateTime::from_timestamp(lo, 0).ok_or("UTC boundary out of range")?,
                end: DateTime::from_timestamp(hi, 0).ok_or("UTC boundary out of range")?,
                start_reason,
                end_reason,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    segments.try_into()
}

/// Translate already-validated civil precision into the reusable UTC grid.
/// This accepts the fields of a prepared request without depending on application types.
pub fn resolve_prepared_window(
    exact_utc: Option<DateTime<Utc>>,
    civil_window: Option<&crate::domain::CivilInterval>,
    timezone: Option<&str>,
    precision: &crate::domain::CivilPrecision,
    max_civil_window_seconds: i32,
) -> Result<UtcSecondWindow, String> {
    use crate::domain::CivilPrecision;
    if let Some(instant) = exact_utc {
        return UtcSecondWindow::exact(instant);
    }
    let window = civil_window.ok_or("missing civil interval")?;
    let timezone = timezone
        .map(str::parse::<Tz>)
        .transpose()
        .map_err(|_| "invalid civil timezone")?;
    let reason = match precision {
        CivilPrecision::Approximate {
            interval: Some(_), ..
        } => WindowBoundaryReason::ExplicitStart,
        _ => WindowBoundaryReason::CivilDayStart,
    };
    resolve_civil_window(
        window.start,
        window.end,
        timezone,
        reason,
        max_civil_window_seconds,
    )
}
