use super::{list, lookup, text};
use serde_json::Value;
use std::sync::OnceLock;

fn station_threshold(school: &str) -> f64 {
    static PROFILES: OnceLock<Value> = OnceLock::new();
    let profiles = PROFILES.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../json_db/astral_calculation_profiles.json"
        ))
        .unwrap()
    });
    list(&profiles["data"])
        .iter()
        .find(|p| p["code"] == school)
        .expect("missing versioned calculation profile")["station_deg_per_day"]
        .as_f64()
        .unwrap()
}

fn verify_motion(facts: &Value, threshold: f64) {
    for position in list(&facts["positions"]) {
        let Some(speed) = position["apparent_speed_deg_per_day"].as_f64() else {
            assert!(position["motion_state_id"].is_null());
            continue;
        };
        let expected = if speed.abs() <= threshold {
            "stationary"
        } else if speed < 0.0 {
            "retrograde"
        } else {
            "direct"
        };
        let state = lookup(
            &facts["dictionary"],
            "motion_states",
            &position["motion_state_id"],
        );
        assert_eq!(
            state["code"],
            expected,
            "{}",
            text(&position["object_code"])
        );
    }
}

fn verify_phase_and_sect(facts: &Value, audit: &Value) {
    let positions = list(&facts["positions"]);
    let position = |code: &str| positions.iter().find(|p| p["object_code"] == code).unwrap();
    let sun = position("sun");
    let moon = position("moon");
    let angle = (moon["longitude_deg"].as_f64().unwrap() - sun["longitude_deg"].as_f64().unwrap())
        .rem_euclid(360.0);
    let phases = [
        "new_moon",
        "waxing_crescent",
        "first_quarter",
        "waxing_gibbous",
        "full_moon",
        "waning_gibbous",
        "last_quarter",
        "waning_crescent",
    ];
    let phase = phases[((angle + 22.5) / 45.0).floor() as usize % 8];
    assert_eq!(facts["geometry"]["lunar_phase"]["phase_code"], phase);
    assert_eq!(audit["lunar_phase_context"]["phase_code"], phase);
    let altitude = sun["altitude_deg"].as_f64().unwrap();
    let horizon = if altitude > 0.0 {
        "above_horizon"
    } else if altitude < 0.0 {
        "below_horizon"
    } else {
        "on_horizon"
    };
    let sect = if altitude > 0.0 {
        "day"
    } else if altitude < 0.0 {
        "night"
    } else {
        "all"
    };
    assert_eq!(facts["geometry"]["sect"]["sun_horizon_position"], horizon);
    assert_eq!(facts["geometry"]["sect"]["chart_sect"], sect);
    assert_eq!(audit["chart_context"]["sect"]["chart_sect"], sect);
}

pub(super) fn verify(school: &str, facts: &Value, audit: &Value) {
    verify_motion(facts, station_threshold(school));
    verify_phase_and_sect(facts, audit);
}
