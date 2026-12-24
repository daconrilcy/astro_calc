//! Module astral_calculator\src\shared\time.rs du moteur astral_calculator.

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Timelike, Utc};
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

pub(crate) fn reference_datetime_utc(date: &str, timezone: &str, time: &str) -> Option<String> {
    let date = NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()?;
    let time = NaiveTime::parse_from_str(time, "%H:%M").ok()?;
    let tz = timezone.parse::<Tz>().ok()?;
    let local = date.and_time(time);
    resolve_local(tz, local, None).map(|resolved| resolved.to_rfc3339())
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
