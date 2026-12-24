//! Canonical UTC second ranges for a civil interval.
use chrono::{DateTime, Duration, NaiveDateTime, TimeZone, Timelike, Utc};
use chrono_tz::Tz;

/// Resolve a half-open whole-second civil interval into sorted, merged UTC ranges.
pub fn civil_ranges(
    start: NaiveDateTime,
    end: NaiveDateTime,
    timezone: Option<Tz>,
) -> Option<Vec<(i64, i64)>> {
    if start >= end || start.nanosecond() != 0 || end.nanosecond() != 0 {
        return None;
    }
    let lower = start.checked_sub_signed(Duration::days(1))?;
    let upper = end.checked_add_signed(Duration::days(1))?;
    let mut uncovered = vec![(lower.and_utc().timestamp(), upper.and_utc().timestamp())];
    let mut covered = Vec::new();
    let zones: Box<dyn Iterator<Item = Tz>> = match timezone {
        Some(zone) => Box::new(std::iter::once(zone)),
        None => Box::new(chrono_tz::TZ_VARIANTS.iter().copied()),
    };
    for zone in zones {
        let mut remaining = Vec::new();
        for (lo, hi) in uncovered {
            split_civil_range(zone, lo, hi, start, end, &mut covered, &mut remaining);
        }
        uncovered = remaining;
        if uncovered.is_empty() {
            break;
        }
    }
    covered.sort_unstable_by_key(|range| range.0);
    Some(merge_second_ranges(covered))
}

fn split_civil_range(
    zone: Tz,
    lo: i64,
    hi: i64,
    start: NaiveDateTime,
    end: NaiveDateTime,
    covered: &mut Vec<(i64, i64)>,
    remaining: &mut Vec<(i64, i64)>,
) {
    let mut run_start = lo;
    let mut previous = None;
    for second in lo..hi {
        let inside = DateTime::from_timestamp(second, 0).is_some_and(|utc| {
            local_from_utc(zone, utc).is_some_and(|local| start <= local && local < end)
        });
        if let Some(was_inside) = previous {
            if was_inside != inside {
                if was_inside {
                    covered.push((run_start, second));
                } else {
                    remaining.push((run_start, second));
                }
                run_start = second;
            }
        }
        previous = Some(inside);
    }
    if previous == Some(true) {
        covered.push((run_start, hi));
    } else {
        remaining.push((run_start, hi));
    }
}

fn merge_second_ranges(ranges: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    let mut merged: Vec<(i64, i64)> = Vec::new();
    for (start, end) in ranges {
        match merged.last_mut() {
            Some(last) if last.1 >= start => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
}

pub fn local_from_utc(zone: Tz, utc: DateTime<Utc>) -> Option<NaiveDateTime> {
    use chrono::Offset;
    let offset = zone
        .offset_from_utc_datetime(&utc.naive_utc())
        .fix()
        .local_minus_utc();
    utc.naive_utc()
        .checked_add_signed(chrono::Duration::seconds(i64::from(offset)))
}
