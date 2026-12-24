use astral_calculator::astrology::uncertainty::{WindowAccumulator, WindowError};
use astral_calculator::domain::{
    CalculatedChartFacts, CalculationProfileSnapshot, ObjectPositionFact,
};
use chrono::{DateTime, Utc};
use serde_json::{json, Value};

fn profile() -> CalculationProfileSnapshot {
    let signs: Vec<_> = (1..=12)
        .map(|id| json!({"id": id, "code": format!("sign_{id}")}))
        .collect();
    let domiciles: Vec<_> = (1..=12)
        .map(|id| json!({"sign_id": id, "chart_object_id": 1, "weight": 1.0}))
        .collect();
    serde_json::from_value(json!({
        "profile": {
            "id": 1, "reference_version_id": 1, "astral_system_id": 1, "code": "test",
            "phase_exact_deg": 0.1, "station_deg_per_day": 0.0001, "max_civil_window_seconds": 180000,
            "intensity_thresholds": {"strong_ratio": 0.2, "moderate_ratio": 0.5, "weak_ratio": 0.8},
            "score_parameters": {
                "essential_score_profile_id": 1, "accidental_score_profile_id": 1, "dominance_score_profile_id": 1,
                "essential_weights": [], "accidental_weights": [], "dominance_weights": [],
                "accidental_parameters": {"id": 1, "code": "test", "overall_score_baseline": 0.0,
                    "overall_score_min": 0.0, "overall_score_max": 1.0, "angle_proximity_max_orb_deg": 1.0}
            },
            "allow_natal_definition_fallback": false, "body_types": {"1": "luminary"}
        },
        "version": "test", "aspects": [], "rules": [], "signs": signs,
        "domiciles": domiciles, "angle_objects": {}, "accidental_conditions": [],
        "accidental_triggers": [], "sect_affinities": []
    })).unwrap()
}

fn facts(longitude: f64) -> CalculatedChartFacts {
    let sign = (longitude.rem_euclid(360.0) / 30.0).floor() as i32 + 1;
    CalculatedChartFacts {
        positions: vec![ObjectPositionFact {
            chart_object_id: 1,
            object_code: "sun".into(),
            object_name: "Sun".into(),
            zodiacal_reference_system_id: 1,
            coordinate_reference_system_id: 1,
            sign_id: sign,
            sign_code: format!("sign_{sign}"),
            sign_name: format!("Sign {sign}"),
            house_id: None,
            house_number: None,
            house_name: None,
            motion_state_id: None,
            horizon_position_id: None,
            longitude_deg: longitude,
            latitude_deg: Some(0.0),
            apparent_speed_deg_per_day: Some(1.0),
            altitude_deg: None,
            is_visible: None,
            facts_json: None,
        }],
        house_cusps: vec![],
        aspects: vec![],
    }
}

fn observe(acc: &mut WindowAccumulator, second: i64, longitude: f64) -> Result<(), WindowError> {
    let instant: DateTime<Utc> = DateTime::from_timestamp(second, 0).unwrap();
    acc.observe(instant, &facts(longitude), &profile(), None)
}

fn encoded(acc: &WindowAccumulator) -> Value {
    serde_json::to_value(acc).unwrap()
}

#[test]
fn joins_at_zero_and_preserves_extrema_after_roundtrip() {
    let mut full = WindowAccumulator::default();
    for (second, longitude) in [(0, 359.8), (1, 0.2), (2, 359.9), (3, 0.1)] {
        observe(&mut full, second, longitude).unwrap();
    }
    let mut left = WindowAccumulator::default();
    let mut right = WindowAccumulator::default();
    observe(&mut left, 0, 359.8).unwrap();
    for (second, longitude) in [(1, 0.2), (2, 359.9), (3, 0.1)] {
        observe(&mut right, second, longitude).unwrap();
    }
    let right: WindowAccumulator = serde_json::from_value(encoded(&right)).unwrap();
    left.merge(right).unwrap();
    assert_eq!(encoded(&left), encoded(&full));
    let summary = left.finish().unwrap();
    let run = &summary.measures["position/1/longitude"][0];
    assert!((run.maximum.unwrapped() - 360.2).abs() < 1e-10);
    assert_eq!(run.maximum.at, 1);
    assert!(
        (summary.measures["position/1/sign_boundary_distance"][0]
            .minimum
            .value
            - 0.1)
            .abs()
            < 1e-10
    );
}

#[test]
fn tangency_double_pass_and_gaps_are_preserved() {
    let mut acc = WindowAccumulator::default();
    for (second, longitude) in [(0, 29.8), (1, 30.1), (2, 29.8), (4, 29.8)] {
        observe(&mut acc, second, longitude).unwrap();
    }
    assert_eq!(observe(&mut acc, 4, 29.8), Err(WindowError::Unordered));
    assert_eq!(observe(&mut acc, 3, 29.8), Err(WindowError::Unordered));
    let summary = acc.finish().unwrap();
    assert_eq!(summary.states["position/1"].len(), 4);
    assert_eq!(summary.measures["position/1/longitude"].len(), 2);
    assert_eq!(
        summary.measures["position/1/sign_boundary_distance"][0]
            .minimum
            .at,
        1
    );
}

#[test]
fn invalid_resume_and_missing_facts_are_rejected() {
    let mut acc = WindowAccumulator::default();
    observe(&mut acc, 0, 1.0).unwrap();
    let original = encoded(&acc);
    for (field, value) in [
        ("seconds", json!(2)),
        ("profile", Value::Null),
        ("local", Value::Null),
        ("states", json!({})),
        ("measures", json!({})),
        ("spans", json!([[2, 1]])),
        ("unexpected", json!(true)),
    ] {
        let mut bad = original.clone();
        bad[field] = value;
        assert!(
            serde_json::from_value::<WindowAccumulator>(bad).is_err(),
            "{field}"
        );
    }
    let mut missing = facts(1.0);
    missing.positions.clear();
    assert_eq!(
        acc.observe(
            DateTime::from_timestamp(1, 0).unwrap(),
            &missing,
            &profile(),
            None
        ),
        Err(WindowError::InvalidFacts)
    );
    assert_eq!(encoded(&acc), original);
    assert_eq!(
        acc.observe(
            DateTime::from_timestamp(1, 1).unwrap(),
            &facts(1.0),
            &profile(),
            None
        ),
        Err(WindowError::FractionalSecond)
    );
}

#[test]
fn mismatched_profile_does_not_change_the_accumulator() {
    let mut left = WindowAccumulator::default();
    observe(&mut left, 0, 1.0).unwrap();
    let before = encoded(&left);
    let mut right = WindowAccumulator::default();
    let mut other_profile = profile();
    other_profile.version = "different".into();
    right
        .observe(
            DateTime::from_timestamp(1, 0).unwrap(),
            &facts(2.0),
            &other_profile,
            None,
        )
        .unwrap();
    assert_eq!(left.merge(right), Err(WindowError::ProfileMismatch));
    assert_eq!(encoded(&left), before);
    let mut invalid = before;
    invalid["local"] = json!(true);
    assert!(serde_json::from_value::<WindowAccumulator>(invalid).is_err());
}
