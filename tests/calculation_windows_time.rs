use astral_calculator::shared::time::{
    resolve_civil_window, UtcSecondSegment, UtcSecondWindow, WindowBoundaryReason as Reason,
};
use chrono::{DateTime, Duration, LocalResult, NaiveDate, TimeZone, Utc};
use chrono_tz::Tz;
use std::collections::BTreeSet;

const MAX_CIVIL_SECONDS: i32 = 180_000;

fn midnight(year: i32, month: u32, day: u32) -> chrono::NaiveDateTime {
    NaiveDate::from_ymd_opt(year, month, day)
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap()
}

fn day_window(date: chrono::NaiveDateTime, zone: Option<Tz>) -> Result<UtcSecondWindow, String> {
    resolve_civil_window(
        date,
        date + Duration::days(1),
        zone,
        Reason::CivilDayStart,
        MAX_CIVIL_SECONDS,
    )
}

// Independent inverse mapping: enumerate civil seconds and both real occurrences.
fn civil_oracle(
    start: chrono::NaiveDateTime,
    end: chrono::NaiveDateTime,
    zone: Tz,
) -> BTreeSet<DateTime<Utc>> {
    let mut result = BTreeSet::new();
    let mut local = start;
    while local < end {
        match zone.from_local_datetime(&local) {
            LocalResult::Single(value) => {
                result.insert(value.with_timezone(&Utc));
            }
            LocalResult::Ambiguous(a, b) => {
                result.insert(a.with_timezone(&Utc));
                result.insert(b.with_timezone(&Utc));
            }
            LocalResult::None => {}
        }
        local += Duration::seconds(1);
    }
    result
}

#[test]
fn civil_days_match_inverse_mapping_including_historical_offsets() {
    for (date, zone, seconds) in [
        (
            midnight(2024, 3, 10),
            chrono_tz::America::New_York,
            23 * 3600,
        ),
        (
            midnight(2024, 11, 3),
            chrono_tz::America::New_York,
            25 * 3600,
        ),
        (midnight(1860, 1, 1), chrono_tz::America::Juneau, 24 * 3600),
        (midnight(1840, 1, 1), chrono_tz::Asia::Manila, 24 * 3600),
        (midnight(1867, 10, 18), chrono_tz::America::Juneau, 0),
    ] {
        let window = day_window(date, Some(zone)).unwrap();
        let actual: BTreeSet<_> = window.seconds_from(0).unwrap().collect();
        let expected = civil_oracle(date, date + Duration::days(1), zone);
        assert_eq!(actual, expected, "{date} {zone}");
        if seconds != 0 {
            assert_eq!(window.total_seconds(), seconds);
        }
        assert_eq!(window.seconds_from(0).unwrap().count(), actual.len());
    }
    assert!(day_window(midnight(2011, 12, 30), Some(chrono_tz::Pacific::Apia)).is_err());
}

#[test]
fn world_union_and_cursor_cover_fifty_hours() {
    for date in [midnight(2000, 1, 1), midnight(2024, 3, 20)] {
        let started = std::time::Instant::now();
        let window = day_window(date, None).unwrap();
        eprintln!("world {date}: {:?}", started.elapsed());
        assert_eq!(window.total_seconds(), 180_000);
        let all: Vec<_> = window.seconds_from(0).unwrap().collect();
        assert_eq!(all.len(), 180_000);
        assert!(all
            .windows(2)
            .all(|pair| pair[0] + Duration::seconds(1) == pair[1]));
        assert_eq!(
            window.seconds_from(179_999).unwrap().next(),
            all.last().copied()
        );
        assert_eq!(window.seconds_from(180_000).unwrap().count(), 0);
        assert!(window.seconds_from(180_001).is_err());
        let serialized = serde_json::to_string(&window).unwrap();
        assert_eq!(
            serde_json::from_str::<UtcSecondWindow>(&serialized).unwrap(),
            window
        );
    }
}

#[test]
fn explicit_interval_crosses_midnight_and_contains_both_fold_occurrences() {
    let start = midnight(2024, 11, 2) + Duration::hours(23);
    let end = midnight(2024, 11, 3) + Duration::hours(3);
    let zone = chrono_tz::America::New_York;
    let window = resolve_civil_window(
        start,
        end,
        Some(zone),
        Reason::ExplicitStart,
        MAX_CIVIL_SECONDS,
    )
    .unwrap();
    assert_eq!(window.total_seconds(), 5 * 3600);
    assert_eq!(
        window.seconds_from(0).unwrap().collect::<BTreeSet<_>>(),
        civil_oracle(start, end, zone)
    );
    assert_eq!(window.segments()[0].start_reason, Reason::ExplicitStart);
    assert_eq!(window.segments()[0].end_reason, Reason::ExplicitEnd);
    assert!(resolve_civil_window(
        start,
        end + Duration::hours(50),
        Some(zone),
        Reason::ExplicitStart,
        MAX_CIVIL_SECONDS,
    )
    .is_err());
}

#[test]
fn deserialization_rejects_invalid_segments_and_preserves_gaps() {
    let start = midnight(2024, 1, 1).and_utc();
    let segment = UtcSecondSegment {
        start,
        end: start + Duration::seconds(2),
        start_reason: Reason::ZoneTransition,
        end_reason: Reason::ZoneTransition,
    };
    assert!(UtcSecondWindow::try_from(vec![segment.clone(), segment.clone()]).is_err());
    let mut next = segment.clone();
    next.start += Duration::seconds(3);
    next.end += Duration::seconds(3);
    let window = UtcSecondWindow::try_from(vec![segment.clone(), next]).unwrap();
    assert_eq!(window.total_seconds(), 4);
    assert_eq!(
        window.seconds_from(2).unwrap().next(),
        Some(start + Duration::seconds(3))
    );
    let invalid = serde_json::to_string(&vec![segment.clone(), segment]).unwrap();
    assert!(serde_json::from_str::<UtcSecondWindow>(&invalid).is_err());
}

#[test]
fn historical_world_union_includes_date_line_offsets() {
    for (date, zone, outside_before) in [
        (midnight(1860, 1, 1), chrono_tz::America::Juneau, true),
        (midnight(1840, 1, 1), chrono_tz::Asia::Manila, false),
    ] {
        let world = day_window(date, None).unwrap();
        let local = civil_oracle(date, date + Duration::days(1), zone);
        let old_start = (date - Duration::hours(14)).and_utc();
        let old_end = (date + Duration::hours(36)).and_utc();
        assert!(local.iter().any(|instant| if outside_before {
            *instant < old_start
        } else {
            *instant >= old_end
        }));
        let instants: BTreeSet<_> = world.seconds_from(0).unwrap().collect();
        assert!(local.is_subset(&instants));
        assert_eq!(world.total_seconds() as usize, instants.len());
    }
}
