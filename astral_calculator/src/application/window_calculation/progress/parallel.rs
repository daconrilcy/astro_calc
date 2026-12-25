use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use super::{classify_runtime, EphemerisEngine, WindowError, WindowPrepared};
use crate::astrology::uncertainty::WindowAccumulator;

// Each worker holds the Swiss lock only during native calls. Small chunks bound
// speculative work and preserve the order of the persisted series.
const CHUNK_SECONDS: u64 = 32;

pub(super) struct Limits<'a> {
    pub(super) cancelled: &'a AtomicBool,
    pub(super) closed: &'a AtomicBool,
    pub(super) deadline: Instant,
    pub(super) block_deadline: Instant,
    pub(super) start: u64,
}

fn chunk<E: EphemerisEngine>(
    prepared: &WindowPrepared,
    engine: &E,
    limits: &Limits<'_>,
    from: u64,
    to: u64,
) -> Result<WindowAccumulator, WindowError> {
    let mut result = WindowAccumulator::default();
    for cursor in from..to {
        if limits.cancelled.load(Ordering::Acquire) || limits.closed.load(Ordering::Acquire) {
            return Err(WindowError::Closed);
        }
        let now = Instant::now();
        if now >= limits.deadline {
            return Err(WindowError::Timeout);
        }
        if cursor > limits.start && now >= limits.block_deadline {
            break;
        }
        prepared
            .calculation
            .observe_second(engine, cursor, &mut result)
            .map_err(classify_runtime)?;
    }
    Ok(result)
}

pub(super) fn observe<E: EphemerisEngine + Sync>(
    accumulator: &mut WindowAccumulator,
    prepared: &WindowPrepared,
    engine: &E,
    limits: Limits<'_>,
    max_block_seconds: u64,
    total: u64,
) -> Result<(), WindowError> {
    let start = limits.start;
    let end = total.min(start.saturating_add(max_block_seconds));
    while accumulator.observed_seconds() < end {
        let cursor = accumulator.observed_seconds();
        if limits.cancelled.load(Ordering::Acquire) || limits.closed.load(Ordering::Acquire) {
            return Err(WindowError::Closed);
        }
        if Instant::now() >= limits.deadline {
            return Err(WindowError::Timeout);
        }
        if cursor > start && Instant::now() >= limits.block_deadline {
            break;
        }
        let mid = end.min(cursor + CHUNK_SECONDS);
        let last = end.min(mid + CHUNK_SECONDS);
        let (first, second) = std::thread::scope(|scope| {
            let other = if mid < last {
                std::thread::Builder::new()
                    .spawn_scoped(scope, || chunk(prepared, engine, &limits, mid, last))
                    .ok()
            } else {
                None
            };
            let first = chunk(prepared, engine, &limits, cursor, mid);
            let second = other.map(|task| {
                task.join()
                    .map_err(|_| WindowError::Unavailable)
                    .and_then(|r| r)
            });
            (first, second)
        });
        let first = first?;
        let count = first.observed_seconds();
        accumulator.merge(first).map_err(|_| super::invariant())?;
        if count != mid - cursor {
            break;
        }
        if let Some(second) = second {
            let second = second?;
            let count = second.observed_seconds();
            accumulator.merge(second).map_err(|_| super::invariant())?;
            if count != last - mid {
                break;
            }
        }
        // If a thread could not be created, the next iteration continues from mid.
    }
    Ok(())
}
