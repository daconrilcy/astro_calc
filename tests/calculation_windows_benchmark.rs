//! Banc synthétique isolé. Les sorties de référence sont des résultats de recette.
mod calculation_windows_guard;
mod calculation_windows_swiss;

use astral_calculator::astrology::uncertainty::WindowAccumulator;
use astral_calculator::domain::AstrologyProfile;
use astral_calculator::features::simplified::AstroSimplifiedNatalRequest;
use calculation_windows_swiss::Setup;
use serde_json::{json, Value};
use std::time::Instant;

struct Case {
    date: String,
    profile: AstrologyProfile,
    simplified: bool,
    block_size: u64,
}

impl Case {
    fn from_env() -> Self {
        let date = std::env::var("WINDOW_BENCH_DATE").unwrap_or_else(|_| "1990-03-12".into());
        assert!(["1990-03-12", "2026-03-29", "2026-10-25"].contains(&date.as_str()));
        let profile = match std::env::var("WINDOW_BENCH_PROFILE").as_deref() {
            Ok("modern") => AstrologyProfile::Modern,
            Ok("traditional") | Err(_) => AstrologyProfile::Traditional,
            _ => panic!("WINDOW_BENCH_PROFILE must be traditional or modern"),
        };
        let simplified = match std::env::var("WINDOW_BENCH_PRODUCT").as_deref() {
            Ok("simplified") => true,
            Ok("natal") | Err(_) => false,
            _ => panic!("WINDOW_BENCH_PRODUCT must be natal or simplified"),
        };
        let block_size = std::env::var("WINDOW_BENCH_BLOCK")
            .map(|v| v.parse::<u64>().expect("valid block size"))
            .unwrap_or(900);
        assert!((1..=900).contains(&block_size));
        Self {
            date,
            profile,
            simplified,
            block_size,
        }
    }

    fn expected_seconds(&self) -> u64 {
        match self.date.as_str() {
            "2026-03-29" => 82_800,
            "2026-10-25" => 90_000,
            _ => 86_400,
        }
    }
}

async fn run(limit: Option<u64>) {
    let case = Case::from_env();
    let setup = Setup::new().await;
    let mut request = setup.request(
        &case.date,
        true,
        json!({"precision":"unknown","timezone":"Europe/Paris"}),
    );
    request.selection.astrology_profile = case.profile;
    request.input.location = Some(
        serde_json::from_value(json!({
            "latitude_deg":45.75,"longitude_deg":4.85
        }))
        .unwrap(),
    );
    let preparation = Instant::now();
    let context = setup.prepare(request).await;
    let preparation_ms = preparation.elapsed().as_millis();
    let total_seconds = context.window().total_seconds();
    assert_eq!(total_seconds, case.expected_seconds());
    let count = limit.unwrap_or(total_seconds).min(total_seconds);
    let started = Instant::now();
    context.check_sources(&setup.engine).unwrap();
    let mut aggregate = WindowAccumulator::default();
    let mut blocks = 0;
    let mut max_block_ms = 0;
    let mut max_block_bytes = 0;
    let mut bytes = 0u64;
    for start in (0..count).step_by(case.block_size as usize) {
        let block_started = Instant::now();
        let mut block = WindowAccumulator::default();
        for cursor in start..(start + case.block_size).min(count) {
            context
                .observe_second(&setup.engine, cursor, &mut block)
                .unwrap();
        }
        let encoded = serde_json::to_vec(&block).unwrap();
        let restored: WindowAccumulator = serde_json::from_slice(&encoded).unwrap();
        aggregate.merge(restored).unwrap();
        blocks += 1;
        bytes += encoded.len() as u64;
        max_block_bytes = max_block_bytes.max(encoded.len());
        max_block_ms = max_block_ms.max(block_started.elapsed().as_millis());
    }
    assert_eq!(aggregate.observed_seconds(), count);
    context.check_sources(&setup.engine).unwrap();
    let summary = aggregate.finish().unwrap();
    let projection = if case.simplified {
        Some(
            AstroSimplifiedNatalRequest::present_window_signs(
                &summary,
                context.profile(),
                context.objects(),
                setup.cusp_warning_orb_deg,
            )
            .unwrap(),
        )
    } else {
        None
    };
    let result = json!({"facts":summary,"simplified":projection});
    let elapsed_ms = started.elapsed().as_millis();
    let encoded = serde_json::to_vec(&result).unwrap();
    eprintln!(
        "date={} profile={} simplified={} seconds={count}/{total_seconds} blocks={blocks} preparation_ms={preparation_ms} elapsed_ms={elapsed_ms} max_block_ms={max_block_ms} max_block_bytes={max_block_bytes} block_bytes_total={bytes} result_bytes={}",
        case.date, case.profile.code(), case.simplified, encoded.len()
    );
    if let Some(path) = std::env::var_os("WINDOW_BENCH_COMPARE") {
        let reference = std::fs::read(path).expect("read reference result");
        if reference != encoded {
            let actual: Value = serde_json::from_slice(&encoded).unwrap();
            let expected: Value = serde_json::from_slice(&reference).unwrap();
            assert_eq!(actual, expected, "business result differs from reference");
            panic!("serialized result differs from reference");
        }
    }
    if let Some(path) = std::env::var_os("WINDOW_BENCH_OUTPUT") {
        std::fs::write(path, encoded).expect("write synthetic result");
    }
}

#[tokio::test]
#[ignore = "isolated recipe database and Swiss ephemerides required"]
async fn benchmark_first_120_seconds() {
    run(Some(120)).await;
}

#[tokio::test]
#[ignore = "exhaustive isolated recipe; may take several minutes"]
async fn benchmark_exhaustive_day() {
    run(None).await;
}
