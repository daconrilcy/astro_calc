mod common;

use astral_calculator::astrology::aspects::{canonical_aspect_orb_deg, detect_aspects};
use astral_calculator::domain::AspectDefinition;
use astral_calculator::domain::ObjectPositionFact;
use astral_calculator::runtime::compat::validate_aspect_definitions;
use common::json_db::{
    major_aspect_definitions_from_json_db_seed,
    major_aspect_family_expected_count_from_json_db_seed,
    major_aspect_family_max_default_orb_deg_from_json_db_seed,
};
use serde_json::json;

fn single_aspect_definition(code: &str, angle: f64, orb: f64) -> Vec<AspectDefinition> {
    vec![AspectDefinition {
        id: 1,
        code: code.to_string(),
        name: code.to_string(),
        angle,
        family: "major".to_string(),
        default_orb_deg: Some(orb),
        max_default_orb_deg: major_aspect_family_max_default_orb_deg_from_json_db_seed(),
    }]
}

fn validate_major_aspects(
    aspects: &[AspectDefinition],
) -> Result<(), astral_calculator::runtime::RuntimeError> {
    validate_aspect_definitions(
        aspects,
        8.0,
        major_aspect_family_expected_count_from_json_db_seed(),
        major_aspect_family_max_default_orb_deg_from_json_db_seed(),
    )
}

fn detect_between(
    longitude_left: f64,
    longitude_right: f64,
    aspects: &[AspectDefinition],
) -> Vec<astral_calculator::domain::AspectFact> {
    detect_aspects(
        &[
            position(1, longitude_left, 0.0),
            position(2, longitude_right, 0.0),
        ],
        aspects,
    )
}

fn orb_limit_from_fact(fact: &astral_calculator::domain::AspectFact) -> Option<f64> {
    fact.calculation_notes_json
        .as_ref()
        .and_then(|notes| notes.get("orb_limit_deg"))
        .and_then(|value| value.as_f64())
}

fn position(id: i32, longitude_deg: f64, speed: f64) -> ObjectPositionFact {
    ObjectPositionFact {
        chart_object_id: id,
        object_code: format!("object_{id}"),
        object_name: format!("Object {id}"),
        zodiacal_reference_system_id: 1,
        coordinate_reference_system_id: 1,
        sign_id: 1,
        sign_code: "aries".to_string(),
        sign_name: "Aries".to_string(),
        house_id: None,
        house_number: None,
        house_name: None,
        motion_state_id: None,
        horizon_position_id: None,
        longitude_deg,
        latitude_deg: None,
        apparent_speed_deg_per_day: Some(speed),
        altitude_deg: None,
        is_visible: None,
        facts_json: None,
    }
}

fn angle_position(
    id: i32,
    object_code: &str,
    angle_point_code: &str,
    longitude_deg: f64,
    axis: &str,
    opposite_angle_code: &str,
) -> ObjectPositionFact {
    ObjectPositionFact {
        chart_object_id: id,
        object_code: object_code.to_string(),
        object_name: object_code.to_string(),
        zodiacal_reference_system_id: 1,
        coordinate_reference_system_id: 1,
        sign_id: 1,
        sign_code: "aries".to_string(),
        sign_name: "Aries".to_string(),
        house_id: None,
        house_number: None,
        house_name: None,
        motion_state_id: None,
        horizon_position_id: None,
        longitude_deg,
        latitude_deg: None,
        apparent_speed_deg_per_day: None,
        altitude_deg: None,
        is_visible: None,
        facts_json: Some(json!({
            "angle_context": {
                "angle_point_code": angle_point_code,
                "axis": axis,
                "opposite_angle_code": opposite_angle_code
            }
        })),
    }
}

#[test]
fn json_db_seed_major_aspects_match_runtime_validation() {
    let aspects = major_aspect_definitions_from_json_db_seed();
    assert_eq!(aspects.len(), 5);
    assert!(validate_major_aspects(&aspects).is_ok());
}

#[test]
fn aspect_phase_uses_relative_speed() {
    let aspects = vec![AspectDefinition {
        id: 1,
        code: "conjunction".to_string(),
        name: "Conjunction".to_string(),
        angle: 0.0,
        family: "major".to_string(),
        default_orb_deg: Some(8.0),
        max_default_orb_deg: major_aspect_family_max_default_orb_deg_from_json_db_seed(),
    }];
    let applying = detect_aspects(&[position(1, 0.0, 1.0), position(2, 2.0, 0.0)], &aspects);
    assert_eq!(applying[0].phase_state, "applying");
    assert_eq!(applying[0].is_applying, Some(true));

    let separating = detect_aspects(&[position(1, 0.0, -1.0), position(2, 2.0, 0.0)], &aspects);
    assert_eq!(separating[0].phase_state, "separating");
    assert_eq!(separating[0].is_applying, Some(false));
}

#[test]
fn structural_angle_axes_are_not_detected_as_aspects() {
    let aspects = vec![AspectDefinition {
        id: 1,
        code: "opposition".to_string(),
        name: "Opposition".to_string(),
        angle: 180.0,
        family: "major".to_string(),
        default_orb_deg: Some(8.0),
        max_default_orb_deg: major_aspect_family_max_default_orb_deg_from_json_db_seed(),
    }];

    let detected = detect_aspects(
        &[
            angle_position(100, "ascendant", "asc", 15.0, "horizontal", "dsc"),
            angle_position(101, "descendant", "dsc", 195.0, "horizontal", "asc"),
            position(1, 15.0, 1.0),
            position(2, 195.0, 0.0),
        ],
        &aspects,
    );

    assert!(!detected.iter().any(|aspect| {
        aspect.source_object_code == "ascendant" && aspect.target_object_code == "descendant"
    }));
    assert!(detected
        .iter()
        .any(|aspect| aspect.source_object_code == "object_1"
            && aspect.target_object_code == "object_2"));
}

#[test]
fn detect_aspects_uses_per_aspect_orb_not_product_fallback() {
    let aspects = vec![
        AspectDefinition {
            id: 1,
            code: "conjunction".to_string(),
            name: "Conjunction".to_string(),
            angle: 0.0,
            family: "major".to_string(),
            default_orb_deg: Some(8.0),
            max_default_orb_deg: major_aspect_family_max_default_orb_deg_from_json_db_seed(),
        },
        AspectDefinition {
            id: 2,
            code: "sextile".to_string(),
            name: "Sextile".to_string(),
            angle: 60.0,
            family: "major".to_string(),
            default_orb_deg: Some(1.0),
            max_default_orb_deg: major_aspect_family_max_default_orb_deg_from_json_db_seed(),
        },
    ];

    let near_conjunction =
        detect_aspects(&[position(1, 0.0, 0.0), position(2, 3.0, 0.0)], &aspects);
    assert!(near_conjunction
        .iter()
        .any(|aspect| aspect.aspect_code == "conjunction"));

    let near_sextile = detect_aspects(&[position(1, 0.0, 0.0), position(2, 58.0, 0.0)], &aspects);
    assert!(!near_sextile
        .iter()
        .any(|aspect| aspect.aspect_code == "sextile"));
}

#[test]
fn canonical_major_aspect_orbs_match_json_db_seed() {
    for aspect in major_aspect_definitions_from_json_db_seed() {
        let code = aspect.code.as_str();
        let angle = aspect.angle;
        let orb = aspect
            .default_orb_deg
            .expect("json_db major aspect must define default_orb_deg");
        let aspect = &single_aspect_definition(code, angle, orb)[0];
        assert_eq!(canonical_aspect_orb_deg(aspect), Some(orb));

        let inside_right = angle - (orb - 0.01);
        let inside = detect_between(
            0.0,
            inside_right,
            &single_aspect_definition(code, angle, orb),
        );
        let inside_fact = inside
            .iter()
            .find(|fact| fact.aspect_code == code)
            .unwrap_or_else(|| panic!("expected {code} inside {orb}° orb"));
        assert_eq!(orb_limit_from_fact(inside_fact), Some(orb));

        let outside_right = angle - (orb + 0.01);
        let outside = detect_between(
            0.0,
            outside_right,
            &single_aspect_definition(code, angle, orb),
        );
        assert!(
            !outside.iter().any(|fact| fact.aspect_code == code),
            "{code} should be outside {orb}° orb at separation {:.2}",
            (outside_right - angle).abs()
        );
    }
}

#[test]
fn detect_aspects_applies_each_canonical_orb_with_full_major_set() {
    let aspects = major_aspect_definitions_from_json_db_seed();

    let conjunction = detect_between(0.0, 7.5, &aspects);
    assert!(conjunction.iter().any(|f| f.aspect_code == "conjunction"));
    assert!(!conjunction.iter().any(|f| f.aspect_code == "sextile"));

    let sextile = detect_between(0.0, 54.0, &aspects);
    assert!(sextile.iter().any(|f| f.aspect_code == "sextile"));

    let square = detect_between(0.0, 84.0, &aspects);
    assert!(square.iter().any(|f| f.aspect_code == "square"));

    let trine = detect_between(0.0, 114.0, &aspects);
    assert!(trine.iter().any(|f| f.aspect_code == "trine"));

    let opposition = detect_between(0.0, 172.0, &aspects);
    assert!(opposition.iter().any(|f| f.aspect_code == "opposition"));
}

#[test]
fn canonical_aspect_orb_deg_rejects_orb_above_family_max() {
    let max = major_aspect_family_max_default_orb_deg_from_json_db_seed();
    let aspect = AspectDefinition {
        id: 1,
        code: "conjunction".to_string(),
        name: "Conjunction".to_string(),
        angle: 0.0,
        family: "major".to_string(),
        default_orb_deg: Some(max + 1.0),
        max_default_orb_deg: max,
    };
    assert_eq!(canonical_aspect_orb_deg(&aspect), None);
    assert!(detect_aspects(&[position(1, 0.0, 0.0), position(2, 3.0, 0.0)], &[aspect]).is_empty());
}

#[test]
fn candidate_refuses_inconsistent_published_aspect_definition() {
    use astral_calculator::astrology::ephemeris::EphemerisEngine;
    use astral_calculator::astrology::profile::ProfileContext;
    use astral_calculator::domain::{
        CalculatedChartFacts, CalculationProfileSnapshot, CalculationReferenceData, ChartObject,
        HouseSystem, NatalChartInput,
    };
    use astral_calculator::runtime::RuntimeError;

    struct FixedEngine;
    impl EphemerisEngine for FixedEngine {
        fn calculate_chart(
            &self,
            _: &NatalChartInput,
            _: &[ChartObject],
            _: &[AspectDefinition],
            _: &HouseSystem,
            _: &CalculationReferenceData,
        ) -> Result<CalculatedChartFacts, RuntimeError> {
            let mut left = position(1, 0.0, 0.0);
            let mut right = position(2, 1.0, 0.0);
            left.apparent_speed_deg_per_day = None;
            right.apparent_speed_deg_per_day = None;
            Ok(CalculatedChartFacts {
                positions: vec![left, right],
                house_cusps: vec![],
                aspects: vec![],
            })
        }
    }

    let profile: CalculationProfileSnapshot = serde_json::from_value(json!({
        "profile": {
            "id": 1, "reference_version_id": 1, "astral_system_id": 1, "code": "traditional",
            "phase_exact_deg": 0.1, "station_deg_per_day": 0.0001, "max_civil_window_seconds": 180000,
            "intensity_thresholds": {"strong_ratio": 0.2, "moderate_ratio": 0.5, "weak_ratio": 0.8},
            "score_parameters": {
                "essential_score_profile_id": 1, "accidental_score_profile_id": 1, "dominance_score_profile_id": 1,
                "essential_weights": [], "accidental_weights": [], "dominance_weights": [],
                "accidental_parameters": {"id": 1, "code": "test", "overall_score_baseline": 0.0,
                    "overall_score_min": 0.0, "overall_score_max": 1.0, "angle_proximity_max_orb_deg": 1.0}
            },
            "allow_natal_definition_fallback": true, "body_types": {"1": "luminary", "2": "personal_planet"}
        },
        "version": "test",
        "aspects": [{"aspect_id": 1, "definition_id": 1, "code": "conjunction", "angle": 0.0,
            "default_orb_deg": 8.0, "intensity_thresholds": {"strong_ratio": 0.2, "moderate_ratio": 0.5, "weak_ratio": 0.8}}],
        "rules": [], "signs": [], "domiciles": [], "angle_objects": {},
        "accidental_conditions": [], "accidental_triggers": [], "sect_affinities": []
    })).unwrap();
    let input = NatalChartInput {
        subject_label: None,
        birth_datetime_utc: "2000-01-01T12:00:00Z".parse().unwrap(),
        latitude_deg: 0.0,
        longitude_deg: 0.0,
        altitude_m: None,
        reference_version_id: 1,
        calculation_profile_id: Some(1),
        zodiacal_reference_system_id: 1,
        coordinate_reference_system_id: 1,
        house_system_id: 1,
        product_code: None,
        language_code: None,
        client_idempotency_key: None,
    };
    let refs = CalculationReferenceData {
        tropical_zodiacal_reference_system_id: 1,
        geocentric_coordinate_reference_system_id: 1,
        signs: vec![],
        houses: vec![],
        motion_states: vec![],
        horizon_positions: vec![],
        angle_points: vec![],
    };
    let houses = HouseSystem {
        id: 1,
        code: "test".into(),
        name: "test".into(),
        calculation_engine_code: "test".into(),
    };
    let mut definition = AspectDefinition {
        id: 1,
        code: "conjunction".into(),
        name: "Conjunction".into(),
        angle: 0.0,
        family: "major".into(),
        default_orb_deg: Some(8.0),
        max_default_orb_deg: 8.0,
    };
    let calculate = |definition: &AspectDefinition| {
        FixedEngine.calculate_profile_chart(
            &input,
            &[],
            std::slice::from_ref(definition),
            Some(&houses),
            &refs,
            &profile,
            ProfileContext::Natal,
        )
    };
    assert_eq!(calculate(&definition).unwrap().aspects.len(), 1);
    definition.angle = 1.0;
    assert!(calculate(&definition).is_err());
    definition.angle = 0.0;
    definition.code = "wrong".into();
    assert!(calculate(&definition).is_err());

    struct ReferenceEngine(std::cell::Cell<usize>);
    impl EphemerisEngine for ReferenceEngine {
        fn calculate_chart(
            &self,
            _: &NatalChartInput,
            _: &[ChartObject],
            _: &[AspectDefinition],
            _: &HouseSystem,
            _: &CalculationReferenceData,
        ) -> Result<CalculatedChartFacts, RuntimeError> {
            self.0.set(self.0.get() + 1);
            Ok(CalculatedChartFacts {
                positions: vec![],
                house_cusps: vec![],
                aspects: vec![],
            })
        }
        fn profile_geocentric_positions(
            &self,
            _: &NatalChartInput,
            _: &[ChartObject],
            _: &CalculationReferenceData,
        ) -> Result<Vec<astral_calculator::domain::ObjectPositionFact>, RuntimeError> {
            self.0.set(self.0.get() + 1);
            Ok(vec![])
        }
    }
    let engine = ReferenceEngine(std::cell::Cell::new(0));
    for system in [None, Some(&houses)] {
        for (zodiac, coordinate, valid) in [(1, 1, true), (2, 1, false), (1, 2, false)] {
            let mut request = input.clone();
            request.zodiacal_reference_system_id = zodiac;
            request.coordinate_reference_system_id = coordinate;
            let before = engine.0.get();
            let result = engine.calculate_profile_chart(
                &request,
                &[],
                &[],
                system,
                &refs,
                &profile,
                ProfileContext::Natal,
            );
            assert_eq!(result.is_ok(), valid);
            assert_eq!(engine.0.get() - before, usize::from(valid));
        }
    }
}
