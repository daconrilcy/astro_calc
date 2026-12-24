mod calculation_windows_guard;
mod calculation_windows_long_http;
mod calculation_windows_swiss;

use astral_calculator::features::simplified::AstroSimplifiedNatalRequest;
use calculation_windows_swiss::{run_blocks, Setup};
use serde_json::json;

async fn exhaustive_day(date: &str) -> (Setup, astral_calculator::astrology::uncertainty::WindowSummary,
astral_calculator::features::natal::application::natal_calculation_service::PreparedCalculationWindow){
    let setup = Setup::new().await;
    let context = setup
        .prepare(setup.request(date, false, json!({"precision":"unknown"})))
        .await;
    assert_eq!(context.window().total_seconds(), 180_000);
    let summary = run_blocks(&setup, &context, 900);
    assert_eq!(summary.observed_seconds, 180_000);
    assert!(!summary.states.keys().any(|key| key.starts_with("cusp/")));
    (setup, summary, context)
}

#[tokio::test]
async fn january_2000_moon_stable_sign_has_nonconstant_longitude() {
    let (setup, summary, context) = exhaustive_day("2000-01-01").await;
    let moon = context
        .objects()
        .iter()
        .find(|o| o.code.eq_ignore_ascii_case("moon"))
        .unwrap();
    let key = format!("position/{}/longitude", moon.id);
    let range = &summary.measures[&key][0];
    assert!(range.minimum.unwrapped() < 211.0 && range.maximum.unwrapped() > 235.0);
    report_body(&summary, moon.id);
    let signs = AstroSimplifiedNatalRequest::present_window_signs(
        &summary,
        context.profile(),
        context.objects(),
        setup.cusp_warning_orb_deg,
    )
    .unwrap();
    assert!(signs["facts"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["object_code"] == moon.code && f["sign_code"] == "scorpio"));
    assert!(signs["cusp_warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| warning["object_code"] == moon.code
            && warning["orb_deg"].as_f64().unwrap() < setup.cusp_warning_orb_deg));
}

#[tokio::test]
async fn march_2024_sun_and_moon_have_multiple_possible_signs() {
    let (setup, summary, context) = exhaustive_day("2024-03-20").await;
    for object in context
        .objects()
        .iter()
        .filter(|o| o.code.eq_ignore_ascii_case("sun") || o.code.eq_ignore_ascii_case("moon"))
    {
        report_body(&summary, object.id);
    }
    let signs = AstroSimplifiedNatalRequest::present_window_signs(
        &summary,
        context.profile(),
        context.objects(),
        setup.cusp_warning_orb_deg,
    )
    .unwrap();
    for (code, expected) in [("sun", ["pisces", "aries"]), ("moon", ["cancer", "leo"])] {
        let fact = signs["ambiguous_facts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| {
                f["object_code"]
                    .as_str()
                    .unwrap()
                    .eq_ignore_ascii_case(code)
            })
            .unwrap();
        assert_eq!(fact["possible_sign_codes"], json!(expected), "{code}");
    }
}

fn report_body(summary: &astral_calculator::astrology::uncertainty::WindowSummary, id: i32) {
    let key = format!("position/{id}");
    for (name, runs) in [
        ("longitude", &summary.measures[&format!("{key}/longitude")]),
        (
            "sign_boundary_distance",
            &summary.measures[&format!("{key}/sign_boundary_distance")],
        ),
    ] {
        for run in runs {
            let utc = |at| {
                chrono::DateTime::from_timestamp(at, 0)
                    .unwrap()
                    .to_rfc3339()
            };
            println!(
                "{key} {name} min={} at={} max={} at={}",
                run.minimum.unwrapped(),
                utc(run.minimum.at),
                run.maximum.unwrapped(),
                utc(run.maximum.at)
            );
        }
    }
    for run in &summary.states[&key] {
        println!(
            "{key} sign_id={} from={} through={}",
            run.state["sign_id"],
            chrono::DateTime::from_timestamp(run.first, 0).unwrap(),
            chrono::DateTime::from_timestamp(run.last, 0).unwrap()
        );
    }
}
