use super::{list, lookup, number};
use serde::Deserialize;
use serde_json::Value;

const SIGNS: [&str; 12] = [
    "aries",
    "taurus",
    "gemini",
    "cancer",
    "leo",
    "virgo",
    "libra",
    "scorpio",
    "sagittarius",
    "capricorn",
    "aquarius",
    "pisces",
];
const TRADITIONAL: [&str; 12] = [
    "mars", "venus", "mercury", "moon", "sun", "mercury", "venus", "mars", "jupiter", "saturn",
    "saturn", "jupiter",
];
const MODERN: [&str; 12] = [
    "mars", "venus", "mercury", "moon", "sun", "mercury", "venus", "pluto", "jupiter", "saturn",
    "uranus", "neptune",
];

#[derive(Deserialize)]
struct Cohort {
    houses: Vec<Witness>,
}

#[derive(Deserialize)]
struct Witness {
    case: String,
    house_system: String,
    house_number: i64,
    sign: String,
    traditional_ruler: String,
}

fn sign_index(longitude: f64) -> usize {
    assert!(longitude.is_finite());
    (longitude.rem_euclid(360.0) / 30.0).floor() as usize
}

fn longitude(value: &Value) -> f64 {
    value["longitude_deg"].as_f64().unwrap()
}

fn physical_house(longitude: f64, cusps: &[Value]) -> i64 {
    let cusp = cusps
        .iter()
        .min_by(|a, b| {
            let distance = |v: &Value| (longitude - self::longitude(v)).rem_euclid(360.0);
            distance(a).total_cmp(&distance(b))
        })
        .unwrap();
    number(&cusp["house_number"])
}

fn verify_cusp(cusp: &Value, dictionary: &Value, rulers: &[&str; 12]) {
    let index = sign_index(longitude(cusp));
    let sign = lookup(dictionary, "signs", &cusp["sign_id"]);
    assert_eq!(sign["code"], SIGNS[index]);
    let ruler = lookup(dictionary, "objects", &cusp["ruler_object_id"]);
    assert_eq!(ruler["code"], rulers[index]);
    let domicile = lookup(dictionary, "domiciles", &cusp["sign_id"]);
    assert_eq!(domicile["object_id"], cusp["ruler_object_id"]);
    assert_eq!(domicile["weight"], cusp["ruler_weight"]);
}

fn verify_historical(case: &str, system: &str, cusps: &[Value], dictionary: &Value) {
    let cohort: Cohort = serde_json::from_str(include_str!(
        "../../fixtures/calculation/historical_house_cohort.json"
    ))
    .unwrap();
    assert_eq!(cohort.houses.len(), 96);
    let mut keys = std::collections::BTreeSet::new();
    for witness in &cohort.houses {
        assert!(matches!(
            witness.case.as_str(),
            "A" | "B" | "C" | "D" | "E" | "F" | "G" | "H"
        ));
        assert!(matches!(
            witness.house_system.as_str(),
            "placidus" | "whole_sign" | "equal" | "porphyry"
        ));
        assert!((1..=12).contains(&witness.house_number));
        assert!(keys.insert((&witness.case, &witness.house_system, witness.house_number)));
    }
    let selected: Vec<_> = cohort
        .houses
        .iter()
        .filter(|w| w.case == case && w.house_system == system)
        .collect();
    assert_eq!(selected.len(), 3, "{case} {system} historical cohort");
    for witness in selected {
        let cusp = cusps
            .iter()
            .find(|c| number(&c["house_number"]) == witness.house_number)
            .unwrap();
        let index = sign_index(longitude(cusp));
        assert_eq!(
            SIGNS[index], witness.sign,
            "{case} {system} house {}",
            witness.house_number
        );
        assert_eq!(TRADITIONAL[index], witness.traditional_ruler);
        assert_eq!(
            lookup(dictionary, "signs", &cusp["sign_id"])["code"],
            witness.sign
        );
    }
}

fn verify_angles(facts: &Value, audit: &Value, projection: &Value, cusps: &[Value]) {
    let angles = list(&audit["angles"]);
    assert_eq!(angles.len(), 4);
    for (code, projection_key) in [
        ("ascendant", "ascendant"),
        ("descendant", "descendant"),
        ("mc", "midheaven"),
        ("ic", "imum_coeli"),
    ] {
        let positions = list(&facts["positions"]);
        let position = positions.iter().find(|p| p["object_code"] == code).unwrap();
        let angle = angles.iter().find(|a| a["angle_code"] == code).unwrap();
        let house = physical_house(longitude(position), cusps);
        let sign = SIGNS[sign_index(longitude(position))];
        assert_eq!(position["house_number"], house, "{code}");
        assert_eq!(position["sign_code"], sign);
        assert_eq!(angle["house_number"], house);
        assert_eq!(angle["sign_code"], sign);
        assert_eq!(angle["sign_id"], position["sign_id"]);
        assert_eq!(projection["angles"][projection_key]["house"], house);
        assert_eq!(
            projection["angles"][projection_key]["sign"],
            angle["sign_name"]
        );
    }
}

fn verify_positions(facts: &Value, audit: &Value, cusps: &[Value]) {
    let positions = list(&facts["positions"]);
    let audit_positions = list(&audit["positions"]);
    assert_eq!(positions.len(), 14);
    assert_eq!(audit_positions.len(), 14);
    for position in positions {
        let sign = SIGNS[sign_index(longitude(position))];
        let house = physical_house(longitude(position), cusps);
        assert_eq!(position["sign_code"], sign);
        assert_eq!(position["house_number"], house);
        let rendered = audit_positions
            .iter()
            .find(|p| p["object_code"] == position["object_code"])
            .unwrap();
        assert_eq!(rendered["sign_code"], sign);
        assert_eq!(rendered["house_number"], house);
    }
}

pub(super) fn verify(
    case: &str,
    school: &str,
    system: &str,
    facts: &Value,
    audit: &Value,
    projection: &Value,
) {
    let rulers = match school {
        "traditional" => &TRADITIONAL,
        "modern" => &MODERN,
        _ => panic!("unknown school {school}"),
    };
    let cusps = list(&facts["house_cusps"]);
    assert_eq!(cusps.len(), 12);
    let dictionary = &facts["dictionary"];
    let mut seen = std::collections::BTreeSet::new();
    for cusp in cusps {
        assert!(seen.insert(number(&cusp["house_number"])));
        verify_cusp(cusp, dictionary, rulers);
    }
    verify_historical(case, system, cusps, dictionary);
    verify_positions(facts, audit, cusps);
    verify_angles(facts, audit, projection, cusps);
}
