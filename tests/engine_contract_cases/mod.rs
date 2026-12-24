use super::*;
#[test]
fn llm_projection_levels_share_identical_structure() {
    let compact = build_level("compact");
    let standard = build_level("standard");
    let rich = build_level("rich");

    assert_eq!(
        top_level_keys(&compact),
        top_level_keys(&standard),
        "compact vs standard top-level keys"
    );
    assert_eq!(
        top_level_keys(&standard),
        top_level_keys(&rich),
        "standard vs rich top-level keys"
    );

    for level in [
        ("compact", &compact),
        ("standard", &standard),
        ("rich", &rich),
    ] {
        let errors = validate_schema(level.1, LLM_SCHEMA);
        assert!(
            errors.is_empty(),
            "{} llm schema errors:\n{}",
            level.0,
            errors.join("\n")
        );
        assert_no_technical_ids(level.1);
        assert_no_language_or_tone(level.1);
        assert_eq!(
            level.1["contract_version"], "llm_projection_natal_v1",
            "{} contract_version",
            level.0
        );
        assert_eq!(level.1["projection_level"], level.0);
        if level.0 == "compact" {
            assert_compact_profile_rules(level.1);
        }
    }

    assert!(
        compact["placements"]["supporting"]
            .as_array()
            .unwrap()
            .len()
            <= standard["placements"]["supporting"]
                .as_array()
                .unwrap()
                .len()
    );
    assert!(
        standard["placements"]["supporting"]
            .as_array()
            .unwrap()
            .len()
            <= rich["placements"]["supporting"].as_array().unwrap().len()
    );
}

#[test]
fn llm_projection_golden_compact_standard_rich() {
    let cases = [
        ("compact", LLM_GOLDEN_COMPACT),
        ("standard", LLM_GOLDEN_STANDARD),
        ("rich", LLM_GOLDEN_RICH),
    ];

    for (level, path) in cases {
        let generated = build_level(level);
        assert_no_technical_ids(&generated);
        assert_no_language_or_tone(&generated);
        let golden_raw = fs::read_to_string(path).unwrap_or_else(|_| {
            panic!(
                "missing golden {path}; run UPDATE_LLM_GOLDENS=1 cargo test --test engine_contract_tests llm_projection_golden_compact_standard_rich"
            )
        });
        let golden: Value = serde_json::from_str(&golden_raw).expect("golden json");
        assert_eq!(
            generated, golden,
            "llm projection {level} differs from {path}"
        );
    }
}

#[test]
fn standard_projection_exposes_three_dominant_houses_when_payload_has_three() {
    let payload = load_v14_golden();
    let expected_count = payload.chart_emphasis.dominant_houses.len().min(3);
    assert_eq!(
        expected_count, 3,
        "fixture must keep three dominant houses to guard the basic projection cap"
    );

    let standard = build_level("standard");
    assert_eq!(
        standard["projection_limits"]["effective_limits"]["max_dominant_houses"].as_u64(),
        Some(3),
        "basic/standard projection must expose a three-house cap"
    );
    assert_eq!(
        standard["dominant_themes"]["houses"]
            .as_array()
            .expect("dominant houses")
            .len(),
        expected_count,
        "standard projection must keep up to three scored dominant houses"
    );
}

#[test]
fn write_llm_projection_goldens_when_env_set() {
    if std::env::var("UPDATE_LLM_GOLDENS").ok().as_deref() != Some("1") {
        return;
    }
    for (level, path) in [
        ("compact", LLM_GOLDEN_COMPACT),
        ("standard", LLM_GOLDEN_STANDARD),
        ("rich", LLM_GOLDEN_RICH),
    ] {
        let value = build_level(level);
        let json = serde_json::to_string_pretty(&value).expect("serialize");
        fs::write(path, format!("{json}\n")).expect("write golden");
    }
}

#[test]
fn llm_projection_contains_all_top_level_sections() {
    let rich = build_level("rich");
    for key in [
        "chart",
        "reading_order",
        "core_identity",
        "dominant_themes",
        "placements",
        "angles",
        "strengths",
        "relationship_network",
        "dynamics",
        "house_axes",
        "keywords",
    ] {
        assert!(rich.get(key).is_some(), "missing section {key}");
    }
}

#[test]
fn llm_projection_includes_active_major_aspect() {
    let payload = load_v14_golden();
    let aspect_count = payload
        .signals
        .iter()
        .filter(|s| is_active_major_aspect_signal(s))
        .count();
    assert!(
        aspect_count >= 1,
        "golden must contain at least one major aspect signal"
    );

    let rich = build_level("rich");
    let aspects = rich["dynamics"]["major_aspects"]
        .as_array()
        .expect("major_aspects array");
    assert!(
        !aspects.is_empty(),
        "rich projection must include major aspects"
    );
}

#[test]
fn llm_projection_maps_jupiter_uranus_opposition() {
    let rich = build_level("rich");
    let aspects = rich["dynamics"]["major_aspects"]
        .as_array()
        .expect("major_aspects");
    let jupiter_uranus = aspects
        .iter()
        .find(|aspect| aspect["aspect"] == "Jupiter opposition Uranus")
        .expect("Jupiter opposition Uranus must be projected");
    assert_eq!(jupiter_uranus["objects"], json!(["Jupiter", "Uranus"]));
    assert_eq!(jupiter_uranus["quality"], "Tension");
    assert_eq!(jupiter_uranus["valence"], "Polarizing");
    assert_eq!(jupiter_uranus["phase"], "Separating");
    let orb = jupiter_uranus["orb_degrees"].as_f64().expect("orb");
    assert!(
        (orb - 0.76).abs() < 0.01,
        "orb expected near 0.76, got {orb}"
    );
}

#[test]
fn llm_projection_humanizes_dominant_theme_reasons() {
    let rich = build_level("rich");
    let factors = rich["dominant_themes"]["objects"][0]["supporting_factors"]
        .as_array()
        .expect("supporting_factors");
    let joined = factors
        .iter()
        .filter_map(|v| v.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(!joined.contains("strong_aspect_participant"));
    assert!(!joined.contains("accidental_context"));
}

mod remaining;
