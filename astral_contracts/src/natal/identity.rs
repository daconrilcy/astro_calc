//! Civil identity checks for natal calculator responses.
use chrono::{DateTime, Duration, LocalResult, NaiveDate, NaiveDateTime, TimeZone, Timelike};
use chrono_tz::Tz;
use serde_json::Value;

use crate::CivilPrecision;

fn civil_bounds(date: &str, precision: &CivilPrecision) -> Option<(NaiveDateTime, NaiveDateTime)> {
    let date = NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()?;
    match precision {
        CivilPrecision::Approximate {
            interval: Some(interval),
            ..
        } => Some((interval.start.parse().ok()?, interval.end.parse().ok()?)),
        CivilPrecision::Approximate { .. } | CivilPrecision::Unknown { .. } => {
            let start = date.and_hms_opt(0, 0, 0)?;
            Some((start, start.checked_add_signed(Duration::days(1))?))
        }
        CivilPrecision::Exact { .. } => None,
    }
}

fn timezone(precision: &CivilPrecision) -> Option<Option<Tz>> {
    let zone = match precision {
        CivilPrecision::Approximate { timezone, .. } | CivilPrecision::Unknown { timezone } => {
            timezone
        }
        CivilPrecision::Exact { timezone, .. } => return timezone.parse().ok().map(Some),
    };
    match zone {
        Some(zone) => zone.parse().ok().map(Some),
        None => Some(None),
    }
}

/// Check the declared civil interval and the complete canonical UTC union.
pub fn matches_window(date: &str, precision: &CivilPrecision, result: &Value) -> bool {
    let Some((start, end)) = civil_bounds(date, precision) else {
        return false;
    };
    let Some(zone) = timezone(precision) else {
        return false;
    };
    let expected_zone = match precision {
        CivilPrecision::Approximate { timezone, .. } | CivilPrecision::Unknown { timezone } => {
            timezone.as_deref()
        }
        _ => return false,
    };
    if result["timezone"].as_str() != expected_zone
        || end <= start
        || start.nanosecond() != 0
        || end.nanosecond() != 0
        || (end - start).num_seconds() > i64::from(i32::MAX)
    {
        return false;
    }
    let civil = &result["civil_window"];
    if civil["start"]
        .as_str()
        .and_then(|v| v.parse::<NaiveDateTime>().ok())
        != Some(start)
        || civil["end"]
            .as_str()
            .and_then(|v| v.parse::<NaiveDateTime>().ok())
            != Some(end)
    {
        return false;
    }
    let Some(actual) = response_ranges(result) else {
        return false;
    };
    let Some(expected) = astral_time_window::civil::civil_ranges(start, end, zone) else {
        return false;
    };
    if actual != expected {
        return false;
    }
    let Some(((first, _), (_, end))) = expected.first().zip(expected.last()) else {
        return false;
    };
    let count = expected.iter().try_fold(0u64, |sum, (lo, hi)| {
        sum.checked_add(u64::try_from(hi.checked_sub(*lo)?).ok()?)
    });
    let facts = &result["facts"];
    facts["first_second"].as_i64() == Some(*first)
        && facts["last_second"].as_i64() == end.checked_sub(1)
        && count.is_some_and(|count| facts["observed_seconds"].as_u64() == Some(count))
}

fn response_ranges(result: &Value) -> Option<Vec<(i64, i64)>> {
    result["window"]
        .as_array()?
        .iter()
        .map(|segment| {
            let parse = |key| {
                let time = DateTime::parse_from_rfc3339(segment[key].as_str()?).ok()?;
                (time.timestamp_subsec_nanos() == 0 && time.offset().local_minus_utc() == 0)
                    .then_some(time.timestamp())
            };
            let (lo, hi) = parse("start").zip(parse("end"))?;
            (lo < hi).then_some((lo, hi))
        })
        .collect()
}

/// Check an exact sky result, whose facts contain the UTC second summary.
pub fn matches_sky(date: &str, precision: &CivilPrecision, facts: &Value) -> bool {
    let CivilPrecision::Exact {
        time,
        timezone,
        utc_offset_seconds,
    } = precision
    else {
        return false;
    };
    let Some(local) = NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .ok()
        .zip(time.parse().ok())
        .map(|(date, time)| date.and_time(time))
    else {
        return false;
    };
    if local.nanosecond() != 0 {
        return false;
    }
    let Ok(zone) = timezone.parse::<Tz>() else {
        return false;
    };
    let instant = match zone.from_local_datetime(&local) {
        LocalResult::Single(dt)
            if utc_offset_seconds
                .is_none_or(|o| chrono::Offset::fix(dt.offset()).local_minus_utc() == o) =>
        {
            Some(dt)
        }
        LocalResult::Ambiguous(a, b) => [a, b].into_iter().find(|dt| {
            utc_offset_seconds
                .is_some_and(|o| chrono::Offset::fix(dt.offset()).local_minus_utc() == o)
        }),
        _ => None,
    };
    instant.is_some_and(|dt| {
        facts["first_second"].as_i64() == Some(dt.timestamp())
            && facts["last_second"].as_i64() == Some(dt.timestamp())
            && facts["observed_seconds"].as_u64() == Some(1)
    })
}
