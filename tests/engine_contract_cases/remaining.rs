use super::*;
#[test]
fn llm_projection_fails_when_reason_definition_is_missing() {
    let payload = load_v14_golden();
    let profile = load_profile_from_db("rich");
    let mut definitions = test_catalog().projection_reason_definitions;
    definitions.retain(|definition| definition.reason_code != "essential_dignity");

    let result = build_llm_projection_natal_v1(
        &payload,
        &profile,
        &LlmProjectionBuildContext {
            birth_location_label: "Paris, France",
            language_code: "en",
            zodiac_label: "Tropical",
            coordinate_label: "Geocentric",
            house_system_label: "Placidus",
            house_axes: &[],
            projection_reason_definitions: &definitions,
            projection_label_definitions: projection_context().projection_label_definitions,
            house_references: projection_context().house_references,
            angle_points: projection_context().angle_points,
            motion_states: projection_context().motion_states,
            accidental_condition_definitions: projection_context().accidental_condition_definitions,
            essential_dignity_rules: projection_context().essential_dignity_rules,
        },
    );

    let error = result.expect_err("projection should fail without runtime definition");
    assert_eq!(error.code(), "invalid_projection_reason_definition");
}

#[test]
fn llm_projection_fails_when_projection_label_definition_is_missing() {
    let payload = load_v14_golden();
    let profile = load_profile_from_db("rich");
    let mut labels = projection_label_definitions_from_seed();
    labels.retain(|definition| {
        !(definition.label_family == "dynamic_quality" && definition.label_code == "tension")
    });
    let ctx = projection_context();

    let result = build_llm_projection_natal_v1(
        &payload,
        &profile,
        &LlmProjectionBuildContext {
            birth_location_label: ctx.birth_location_label,
            language_code: "en",
            zodiac_label: ctx.zodiac_label,
            coordinate_label: ctx.coordinate_label,
            house_system_label: ctx.house_system_label,
            house_axes: ctx.house_axes,
            projection_reason_definitions: ctx.projection_reason_definitions,
            projection_label_definitions: &labels,
            house_references: ctx.house_references,
            angle_points: ctx.angle_points,
            motion_states: ctx.motion_states,
            accidental_condition_definitions: ctx.accidental_condition_definitions,
            essential_dignity_rules: ctx.essential_dignity_rules,
        },
    );

    let error = result.expect_err("projection should fail without runtime projection label");
    assert_eq!(error.code(), "invalid_projection_label_definition");
}

#[test]
fn llm_projection_fails_when_accidental_condition_reference_is_missing() {
    let payload = load_v14_golden();
    let profile = load_profile_from_db("rich");
    let mut conditions = accidental_conditions_from_seed();
    conditions.retain(|definition| definition.condition_code != "angular_house");
    let ctx = projection_context();

    let result = build_llm_projection_natal_v1(
        &payload,
        &profile,
        &LlmProjectionBuildContext {
            birth_location_label: ctx.birth_location_label,
            language_code: "en",
            zodiac_label: ctx.zodiac_label,
            coordinate_label: ctx.coordinate_label,
            house_system_label: ctx.house_system_label,
            house_axes: ctx.house_axes,
            projection_reason_definitions: ctx.projection_reason_definitions,
            projection_label_definitions: ctx.projection_label_definitions,
            house_references: ctx.house_references,
            angle_points: ctx.angle_points,
            motion_states: ctx.motion_states,
            accidental_condition_definitions: &conditions,
            essential_dignity_rules: ctx.essential_dignity_rules,
        },
    );

    let error = result.expect_err("projection should fail without accidental condition reference");
    assert_eq!(error.code(), "invalid_projection_label_definition");
}

#[test]
fn llm_projection_fails_when_house_reference_is_missing() {
    let payload = load_v14_golden();
    let profile = load_profile_from_db("rich");
    let mut houses = house_references_from_seed();
    houses.retain(|reference| reference.theme_code != "shared_resources");
    let ctx = projection_context();

    let result = build_llm_projection_natal_v1(
        &payload,
        &profile,
        &LlmProjectionBuildContext {
            birth_location_label: ctx.birth_location_label,
            language_code: "en",
            zodiac_label: ctx.zodiac_label,
            coordinate_label: ctx.coordinate_label,
            house_system_label: ctx.house_system_label,
            house_axes: ctx.house_axes,
            projection_reason_definitions: ctx.projection_reason_definitions,
            projection_label_definitions: ctx.projection_label_definitions,
            house_references: &houses,
            angle_points: ctx.angle_points,
            motion_states: ctx.motion_states,
            accidental_condition_definitions: ctx.accidental_condition_definitions,
            essential_dignity_rules: ctx.essential_dignity_rules,
        },
    );

    let error = result.expect_err("projection should fail without house reference");
    assert_eq!(error.code(), "invalid_projection_label_definition");
}

#[test]
fn llm_projection_never_contains_reason_fallback_marker() {
    let rich = build_level("rich");
    assert!(
        !rich.to_string().contains("reason:"),
        "projection must not contain technical reason fallback markers"
    );
}

#[test]
fn llm_projection_keeps_object_name_in_essential_dignity_reasons() {
    let rich = build_level("rich");
    let objects = rich["dominant_themes"]["objects"]
        .as_array()
        .expect("dominant objects");
    let saturn = objects
        .iter()
        .find(|item| item["name"] == "Saturn")
        .expect("Saturn dominant object");
    let factors = saturn["supporting_factors"]
        .as_array()
        .expect("supporting_factors");
    let labels = factors
        .iter()
        .filter_map(|value| value.as_str())
        .collect::<Vec<_>>();

    assert!(
        labels.contains(&"Saturn in domicile"),
        "expected rendered dignity label with object name, got {labels:?}"
    );
    assert!(
        !labels.contains(&"In domicile"),
        "truncated dignity label leaked into projection: {labels:?}"
    );
}

#[test]
fn llm_projection_humanizes_accidental_conditions() {
    let standard = build_level("standard");
    let conditions = standard["strengths"]["accidental_conditions"]
        .as_array()
        .expect("accidental_conditions");
    assert!(!conditions.is_empty());
    let first = &conditions[0]["conditions"].as_array().expect("conditions")[0];
    let label = first.as_str().expect("condition label");
    assert!(!label.contains('_'));
}

#[test]
fn llm_projection_db_backed_labels_do_not_leak_snake_case() {
    let rich = build_level("rich");

    for entry in rich["strengths"]["accidental_conditions"]
        .as_array()
        .expect("accidental_conditions")
    {
        assert_no_underscore_strings(
            entry["conditions"].as_array().expect("conditions"),
            "condition",
        );
    }

    for entry in rich["dominant_themes"]["objects"]
        .as_array()
        .expect("dominant objects")
    {
        assert_no_underscore_strings(
            entry["supporting_factors"]
                .as_array()
                .expect("supporting_factors"),
            "supporting_factor",
        );
    }

    for entry in rich["house_axes"].as_array().expect("house_axes") {
        let summary = entry["summary"].as_str().expect("summary");
        assert!(
            !summary.contains('_'),
            "house axis summary must not contain snake_case fallback: {summary}"
        );
    }

    for aspect in rich["dynamics"]["major_aspects"]
        .as_array()
        .expect("major_aspects")
    {
        for key in ["quality", "valence", "phase"] {
            let value = aspect[key].as_str().expect("aspect label");
            assert!(
                !value.contains('_'),
                "aspect {key} must not contain snake_case fallback: {value}"
            );
        }
    }
}

#[test]
fn llm_projection_reading_order_has_no_signal_keys() {
    let rich = build_level("rich");
    let serialized = rich["reading_order"].to_string();
    assert!(!serialized.contains("signal_key"));
    assert!(!serialized.contains("object_position:"));
    assert!(!serialized.contains("aspect:jupiter"));
}

#[test]
fn non_expert_does_not_include_scores() {
    for level in ["compact", "standard", "rich"] {
        let projection = build_level(level);
        assert!(
            !projection.to_string().contains("strength_score"),
            "{level} must not expose scores"
        );
        assert!(
            !projection.to_string().contains("overall_score"),
            "{level} must not expose scores"
        );
    }
}

#[test]
fn expert_may_include_scores() {
    let expert = build_level("expert");
    assert!(
        expert.to_string().contains("strength_score")
            || expert["dominant_themes"]["signs"]
                .as_array()
                .and_then(|s| s.first())
                .and_then(|s| s.get("score"))
                .is_some(),
        "expert should expose numeric scores when available"
    );
}

#[test]
fn compact_has_fewer_keywords_than_rich() {
    let compact = build_level("compact");
    let rich = build_level("rich");
    assert!(
        compact["keywords"]["main"].as_array().unwrap().len()
            <= rich["keywords"]["main"].as_array().unwrap().len()
    );
}

#[test]
fn llm_projection_placements_exclude_core_luminaries() {
    let rich = build_level("rich");
    let names = placement_object_names(&rich["placements"]);
    assert!(!names.iter().any(|name| name == "Sun"));
    assert!(!names.iter().any(|name| name == "Moon"));
}

#[test]
fn compact_has_zero_background_placements() {
    let compact = build_level("compact");
    assert_eq!(
        compact["placements"]["background"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
}

#[test]
fn llm_projection_accidental_conditions_are_deduplicated() {
    let standard = build_level("standard");
    for entry in standard["strengths"]["accidental_conditions"]
        .as_array()
        .unwrap()
    {
        let labels: Vec<&str> = entry["conditions"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        let normalized: Vec<String> = labels.iter().map(|s| s.to_ascii_lowercase()).collect();
        assert_eq!(
            normalized.len(),
            normalized
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len(),
            "duplicate accidental labels: {labels:?}"
        );
    }
}

#[test]
fn llm_projection_axis_summary_has_no_snake_case_themes() {
    let rich = build_level("rich");
    let summary = rich["house_axes"][0]["summary"].as_str().expect("summary");
    assert!(
        !summary.contains("shared_resources"),
        "summary must not contain snake_case theme codes: {summary}"
    );
    assert!(
        summary.contains("house 8 (Transformation)"),
        "expected human house 8 theme label: {summary}"
    );
}

#[test]
fn llm_projection_secondary_axis_balance_matches_summary_house() {
    let mut payload = load_v14_golden();
    let axis = payload
        .house_axis_emphasis
        .get_mut(0)
        .expect("house axis fixture");
    axis.primary_house = 8;
    axis.secondary_house = 2;
    axis.polarity_balance = "secondary_house_dominant".to_string();
    axis.interpretive_hint =
        "Resources and Sharing is activated mainly through house 8 (shared_resources), with house 2 (resources) present as a secondary counterpoint."
            .to_string();

    let projection =
        build_llm_projection_natal_v1(&payload, &local_projection_profile(), &projection_context())
            .expect("projection");
    let rich = serde_json::to_value(projection).expect("projection json");
    let axis = &rich["house_axes"][0];

    assert_eq!(axis["balance"].as_str(), Some("Mainly house 8"));
    let summary = axis["summary"].as_str().expect("summary");
    assert!(
        summary.contains("mainly through house 8 (Transformation)"),
        "summary must match the displayed dominant balance: {summary}"
    );
}

#[test]
fn llm_projection_humanizes_axis_supporting_factors() {
    let rich = build_level("rich");
    let axis = rich["house_axes"]
        .as_array()
        .expect("house_axes")
        .iter()
        .find(|axis| axis["axis"].as_str() == Some("Self and Relationship"))
        .expect("self relationship axis");
    let factors = axis["supporting_factors"]
        .as_array()
        .expect("supporting_factors");
    let joined = factors
        .iter()
        .filter_map(|v| v.as_str())
        .collect::<Vec<_>>()
        .join("|");
    assert!(!joined.contains("ascendant angle in house"));
    assert!(!joined.contains("identity theme"));
    assert!(joined.contains("Ascendant emphasizes this house"));
    assert!(joined.contains("Self theme emphasized"));
}

#[test]
fn llm_projection_conditions_exclude_redundant_direct_motion() {
    let rich = build_level("rich");
    for bucket in ["primary", "supporting", "background"] {
        for placement in rich["placements"][bucket].as_array().unwrap() {
            let motion = placement["motion"].as_str();
            let conditions = placement["conditions"].as_array().unwrap();
            if motion == Some("Direct motion") {
                for condition in conditions {
                    assert_ne!(
                        condition.as_str(),
                        Some("Direct motion"),
                        "redundant Direct motion in conditions for {}",
                        placement["object"]
                    );
                }
            }
        }
    }
    let mars = rich["placements"]["supporting"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["object"] == "Mars")
        .expect("Mars placement");
    assert_eq!(mars["motion"], "Direct motion");
    let mars_conditions: Vec<&str> = mars["conditions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(mars_conditions.contains(&"Angular house"));
    assert!(!mars_conditions.contains(&"Direct motion"));
}

#[test]
fn compact_has_fewer_placements_than_rich() {
    let compact = build_level("compact");
    let rich = build_level("rich");
    let compact_total = compact["placements"]["primary"].as_array().unwrap().len()
        + compact["placements"]["supporting"]
            .as_array()
            .unwrap()
            .len()
        + compact["placements"]["background"]
            .as_array()
            .unwrap()
            .len();
    let rich_total = rich["placements"]["primary"].as_array().unwrap().len()
        + rich["placements"]["supporting"].as_array().unwrap().len()
        + rich["placements"]["background"].as_array().unwrap().len();
    assert!(compact_total <= rich_total);
}
