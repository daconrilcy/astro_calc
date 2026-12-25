use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

// Independent correspondence between public codes, Swiss IDs and Horizons targets.
const BODY_IDS: [(&str, i64, i64); 10] = [
    ("sun", 0, 10),
    ("moon", 1, 301),
    ("mercury", 2, 199),
    ("venus", 3, 299),
    ("mars", 4, 499),
    ("jupiter", 5, 599),
    ("saturn", 6, 699),
    ("uranus", 7, 799),
    ("neptune", 8, 899),
    ("pluto", 9, 999),
];

#[derive(Default)]
struct Family {
    count: usize,
    max_error: f64,
    failures: usize,
}

#[derive(Default)]
pub(super) struct Measurements {
    families: BTreeMap<String, Family>,
    failures: Vec<String>,
}

#[derive(Default)]
pub(super) struct Historical {
    counts: BTreeMap<String, usize>,
    maxima: BTreeMap<String, f64>,
    cohort: Value,
}

fn aspect_angle(code: &str) -> f64 {
    match code {
        "conjunction" => 0.0,
        "sextile" => 60.0,
        "square" => 90.0,
        "trine" => 120.0,
        "opposition" => 180.0,
        _ => panic!("unknown historical aspect {code}"),
    }
}

fn historical_phase(a: &Value, b: &Value, angle: f64, threshold: f64) -> (f64, &'static str) {
    let delta =
        (number(a, "longitude_deg") - number(b, "longitude_deg") + 180.0).rem_euclid(360.0) - 180.0;
    let residual = delta.abs() - angle;
    let orb = residual.abs();
    if orb <= threshold {
        return (orb, "exact");
    }
    let speeds = (
        a["apparent_speed_deg_per_day"].as_f64(),
        b["apparent_speed_deg_per_day"].as_f64(),
    );
    let (Some(a_speed), Some(b_speed)) = speeds else {
        return (orb, "indeterminate");
    };
    let derivative = residual.signum() * delta.signum() * (a_speed - b_speed);
    let phase = if derivative < 0.0 {
        "applying"
    } else if derivative > 0.0 {
        "separating"
    } else {
        "indeterminate"
    };
    (orb, phase)
}

pub(super) fn verify_selected_phases(facts: &Value, vector: &Value, threshold: f64) {
    let positions = list(&facts["positions"]);
    for aspect in list(&facts["aspects"]) {
        let position = |side: &str| {
            let id = &aspect[format!("{side}_chart_object_id")];
            let code = &aspect[format!("{side}_object_code")];
            positions
                .iter()
                .find(|p| p["chart_object_id"] == *id && p["object_code"] == *code)
                .expect("aspect endpoint")
        };
        let angle = aspect_angle(aspect["aspect_code"].as_str().unwrap());
        let notes = &aspect["calculation_notes_json"];
        assert_eq!(number(notes, "exact_angle_deg"), angle);
        assert_eq!(number(notes, "phase_exact_deg"), threshold);
        let (orb, phase) =
            historical_phase(position("source"), position("target"), angle, threshold);
        assert!((orb - number(aspect, "orb_deg")).abs() * 3600.0 <= 1.0);
        assert_eq!(aspect["phase_state"], phase, "{aspect}");
        assert_eq!(aspect["is_exact"], phase == "exact");
        let applying = match phase {
            "applying" => Value::Bool(true),
            "separating" => Value::Bool(false),
            _ => Value::Null,
        };
        assert_eq!(aspect["is_applying"], applying);
        verify_neighbor_phase(position("source"), position("target"), vector, angle, phase);
    }
}

fn verify_neighbor_phase(a: &Value, b: &Value, vector: &Value, angle: f64, phase: &str) {
    if phase == "exact"
        || a["apparent_speed_deg_per_day"].is_null()
        || b["apparent_speed_deg_per_day"].is_null()
    {
        return;
    }
    assert!(
        matches!(phase, "applying" | "separating"),
        "unoriented moving pair"
    );
    let reference = |position: &Value| {
        let code = position["object_code"].as_str().unwrap();
        list(&vector["bodies"])
            .iter()
            .find(|b| b["object_code"] == code)
            .expect("oriented body must have an independent longitude reference")
    };
    let (a, b) = (reference(a), reference(b));
    let distance = |field: &str| (circular(number(a, field), number(b, field)) - angle).abs();
    let change = distance("longitude_plus_60s_deg") - distance("longitude_minus_60s_deg");
    assert!(
        change.abs() > 1e-10,
        "ambiguous neighbor phase: {a} {b} angle={angle}"
    );
    let expected = if change < 0.0 {
        "applying"
    } else {
        "separating"
    };
    assert_eq!(phase, expected, "neighbor phase: {a} {b} angle={angle}");
}

fn body_reference<'a>(code: &str, object: &Value, vector: &'a Value) -> Option<&'a Value> {
    let &(_, swe_id, jpl_id) = BODY_IDS.iter().find(|(name, _, _)| *name == code)?;
    assert_eq!(object["code"], code);
    assert_eq!(
        object["swe_id"].as_i64(),
        Some(swe_id),
        "native ID for {code}"
    );
    let body = list(&vector["bodies"])
        .iter()
        .find(|b| b["object_code"] == code)
        .expect("body reference by code");
    assert_eq!(body["swe_id"].as_i64(), Some(swe_id));
    assert_eq!(body["jpl_id"].as_i64(), Some(jpl_id));
    Some(body)
}

impl Historical {
    pub(super) fn new() -> Self {
        let cohort: Value = serde_json::from_str(include_str!(
            "../fixtures/calculation/historical_aspect_cohort.json"
        ))
        .unwrap();
        assert_eq!(list(&cohort["aspects"]).len(), 213);
        assert_eq!(cohort["phase_threshold_deg"], 0.1);
        Self {
            cohort,
            ..Self::default()
        }
    }

    pub(super) fn verify(&mut self, case: &str, school: &str, facts: &Value) {
        let positions = list(&facts["positions"]);
        for witness in list(&self.cohort["aspects"])
            .iter()
            .filter(|w| w["case"] == case)
        {
            let position = |field: &str| {
                positions
                    .iter()
                    .find(|p| p["object_code"] == witness[field])
                    .unwrap()
            };
            let a = position("source");
            let b = position("target");
            let angle = aspect_angle(witness["aspect"].as_str().unwrap());
            let (orb, phase) =
                historical_phase(a, b, angle, number(&self.cohort, "phase_threshold_deg"));
            assert_eq!(
                phase, witness["phase"],
                "{case} {school} historical {witness}"
            );
            let error = (orb - number(witness, "orb_deg")).abs() * 3600.0;
            // Historical angle orbs used a different time scale. Their phases remain
            // witnesses; absolute angle accuracy is measured against aligned SOFA.
            if a["apparent_speed_deg_per_day"].is_number()
                && b["apparent_speed_deg_per_day"].is_number()
            {
                assert!(
                    error <= 1.0,
                    "{case} {school} historical body orb {error}: {witness}"
                );
            }
            let kind = if phase == "exact"
                && (a["apparent_speed_deg_per_day"].is_null()
                    || b["apparent_speed_deg_per_day"].is_null())
            {
                "angle_exact"
            } else {
                phase
            };
            *self.counts.entry(format!("{school}/{kind}")).or_default() += 1;
            let key = format!("{case}/{school}/historical_orb");
            let maximum = self.maxima.entry(key).or_default();
            *maximum = maximum.max(error);
        }
    }

    pub(super) fn finish(self) {
        for school in ["traditional", "modern"] {
            let count = |kind: &str| {
                self.counts
                    .get(&format!("{school}/{kind}"))
                    .copied()
                    .unwrap_or_default()
            };
            assert_eq!(count("applying") + count("separating"), 93);
            assert_eq!(count("exact"), 4);
            assert_eq!(count("indeterminate"), 114);
            assert_eq!(count("angle_exact"), 2);
        }
        for (key, max) in self.maxima {
            eprintln!("V15 {key}: max={max:.9} arcsec");
        }
        eprintln!("V15 historical counts: {:?}", self.counts);
    }
}

fn number(value: &Value, field: &str) -> f64 {
    value[field]
        .as_f64()
        .unwrap_or_else(|| panic!("missing number {field}: {value}"))
}

fn list(value: &Value) -> &[Value] {
    value.as_array().expect("array")
}

fn circular(a: f64, b: f64) -> f64 {
    ((a - b + 180.0).rem_euclid(360.0) - 180.0).abs()
}

impl Measurements {
    fn record(
        &mut self,
        case: &str,
        school: &str,
        system: &str,
        family: &str,
        item: &str,
        error: f64,
    ) {
        let key = format!("{case}/{school}/{system}/{family}");
        let result = self.families.entry(key.clone()).or_default();
        result.count += 1;
        result.max_error = result.max_error.max(error);
        if !error.is_finite() || error > 1.0 {
            result.failures += 1;
            let unit = unit(family);
            self.failures
                .push(format!("{key}/{item}: {error:.9} {unit}"));
        }
    }

    pub(super) fn verify(&mut self, vector: &Value, school: &str, system: &str, response: &Value) {
        let case = vector["case"].as_str().unwrap();
        let facts = &response["facts"];
        self.verify_units_and_time(case, school, system, vector, facts);
        self.verify_positions(case, school, system, vector, facts);
        self.verify_cusps(case, school, system, vector, facts);
    }

    fn verify_units_and_time(
        &mut self,
        case: &str,
        school: &str,
        system: &str,
        vector: &Value,
        facts: &Value,
    ) {
        let units = &facts["dictionary"]["units"];
        for field in ["longitude_deg", "latitude_deg", "altitude_deg"] {
            assert_eq!(units[field], "degree");
        }
        assert_eq!(units["apparent_speed_deg_per_day"], "degree_per_day");
        assert_eq!(units["jd_tt"], "julian_day_tt");
        assert_eq!(units["jd_ut1"], "julian_day_ut1");
        for field in ["jd_tt", "jd_ut1"] {
            let error =
                (number(&facts["provenance"], field) - number(vector, field)).abs() * 86400.0;
            self.record(case, school, system, field, "time (seconds)", error);
        }
    }

    fn verify_positions(
        &mut self,
        case: &str,
        school: &str,
        system: &str,
        vector: &Value,
        facts: &Value,
    ) {
        let positions = list(&facts["positions"]);
        assert_eq!(positions.len(), 14);
        let mut seen = BTreeSet::new();
        let mut bodies = BTreeSet::new();
        let objects = facts["dictionary"]["objects"].as_object().unwrap();
        for position in positions {
            let code = position["object_code"].as_str().unwrap();
            assert!(seen.insert(code));
            let id = position["chart_object_id"].as_i64().unwrap().to_string();
            let object = &objects[&id];
            assert_eq!(object["code"], code);
            if let Some(body) = body_reference(code, object, vector) {
                assert!(bodies.insert(code));
                for (field, family, wrap) in [
                    ("longitude_deg", "longitude", true),
                    ("latitude_deg", "latitude", false),
                    ("altitude_deg", "altitude", false),
                    ("apparent_speed_deg_per_day", "speed", false),
                ] {
                    let ref_field = if family == "speed" {
                        "speed_deg_per_day"
                    } else {
                        field
                    };
                    let actual = number(position, field);
                    let expected = number(body, ref_field);
                    let delta = if wrap {
                        circular(actual, expected)
                    } else {
                        (actual - expected).abs()
                    };
                    self.record(case, school, system, family, code, delta * 3600.0);
                }
            } else {
                assert!(
                    object["swe_id"].is_null(),
                    "angle {code} has a native body ID"
                );
                let angle = match code {
                    "ascendant" => "asc",
                    "mc" => "mc",
                    "descendant" => "dsc",
                    "ic" => "ic",
                    _ => panic!("unexpected angle {code}"),
                };
                let delta = circular(
                    number(position, "longitude_deg"),
                    number(&vector["angles"], angle),
                );
                self.record(case, school, system, "angle", code, delta * 3600.0);
            }
        }
        let expected_bodies: BTreeSet<_> = BODY_IDS.iter().map(|(code, _, _)| *code).collect();
        assert_eq!(expected_bodies.len(), 10);
        assert_eq!(bodies, expected_bodies);
    }

    fn verify_cusps(
        &mut self,
        case: &str,
        school: &str,
        system: &str,
        vector: &Value,
        facts: &Value,
    ) {
        let cusps = list(&facts["house_cusps"]);
        let expected = list(&vector["cusps"][system]);
        assert_eq!(cusps.len(), 12);
        assert_eq!(expected.len(), 12);
        let mut houses = BTreeSet::new();
        for cusp in cusps {
            let house = cusp["house_number"].as_u64().unwrap();
            assert!((1..=12).contains(&house) && houses.insert(house));
            let reference = expected[house as usize - 1].as_f64().unwrap();
            let delta = circular(number(cusp, "longitude_deg"), reference);
            self.record(
                case,
                school,
                system,
                "cusp",
                &house.to_string(),
                delta * 3600.0,
            );
        }
    }

    pub(super) fn finish(self) {
        for (key, family) in &self.families {
            let unit = unit(key.rsplit('/').next().unwrap());
            eprintln!(
                "V15 {key}: n={} max={:.9} {unit} errors={}",
                family.count, family.max_error, family.failures
            );
        }
        assert!(
            self.failures.is_empty(),
            "V15 numerical failures: {:#?}",
            self.failures
        );
    }
}

fn unit(family: &str) -> &'static str {
    if family.starts_with("jd_") {
        "seconds"
    } else if family == "speed" {
        "arcsec/day"
    } else {
        "arcsec"
    }
}

#[test]
#[should_panic(expected = "native ID for neptune")]
fn rejects_neptune_with_uranus_native_id() {
    let vector: Value = serde_json::from_str(include_str!(
        "../fixtures/calculation/accuracy_vectors.json"
    ))
    .unwrap();
    let object = serde_json::json!({"code": "neptune", "swe_id": 7});
    body_reference("neptune", &object, &vector["cases"][0]);
}

#[test]
#[should_panic(expected = "V15 numerical failures")]
fn rejects_neptune_with_uranus_coordinates() {
    let file: Value = serde_json::from_str(include_str!(
        "../fixtures/calculation/accuracy_vectors.json"
    ))
    .unwrap();
    let vector = &file["cases"][0];
    let object = serde_json::json!({"code": "neptune", "swe_id": 8});
    let neptune = body_reference("neptune", &object, vector).unwrap();
    let uranus = list(&vector["bodies"])
        .iter()
        .find(|b| b["object_code"] == "uranus")
        .unwrap();
    let error = circular(
        number(uranus, "longitude_deg"),
        number(neptune, "longitude_deg"),
    ) * 3600.0;
    let mut measurements = Measurements::default();
    measurements.record("A", "test", "placidus", "longitude", "neptune", error);
    measurements.finish();
}
