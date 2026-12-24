use serde_json::Value;

fn list(v: &Value) -> &[Value] {
    v.as_array().expect("array")
}

fn reference<'a>(dict: &'a Value, collection: &str, id: &Value) -> &'a Value {
    let key = id.as_i64().expect("integer reference").to_string();
    dict[collection]
        .get(&key)
        .unwrap_or_else(|| panic!("missing {collection}/{key}"))
}

fn position_refs(dict: &Value, position: &Value) {
    let object = reference(dict, "objects", &position["chart_object_id"]);
    assert_eq!(object["code"], position["object_code"]);
    let sign = reference(dict, "signs", &position["sign_id"]);
    assert_eq!(sign["code"], position["sign_code"]);
    if !position["house_id"].is_null() {
        let house = reference(dict, "houses", &position["house_id"]);
        assert_eq!(house["number"], position["house_number"]);
    }
    for (field, collection) in [
        ("motion_state_id", "motion_states"),
        ("horizon_position_id", "horizon_positions"),
    ] {
        if !position[field].is_null() {
            reference(dict, collection, &position[field]);
        }
    }
}

fn aspect_refs(dict: &Value, aspect: &Value) {
    for field in ["source_chart_object_id", "target_chart_object_id"] {
        reference(dict, "objects", &aspect[field]);
    }
    let definition = reference(dict, "aspects", &aspect["aspect_id"]);
    assert_eq!(definition["code"], aspect["aspect_code"]);
    let notes = &aspect["calculation_notes_json"];
    if !notes["selected_rule_id"].is_null() {
        let rule = reference(dict, "orb_rules", &notes["selected_rule_id"]);
        assert_eq!(rule["aspect_id"], aspect["aspect_id"]);
        assert_eq!(rule["limit_deg"], notes["orb_limit_deg"]);
    } else {
        assert!(!notes["fallback_definition_id"].is_null());
        assert_eq!(definition["definition_id"], notes["fallback_definition_id"]);
    }
    for candidate in list(&notes["orb_candidates"]) {
        reference(dict, "orb_rules", &candidate["rule_id"]);
    }
}

fn geometry_refs(dict: &Value, geometry: &Value) {
    for chain in list(&geometry["rulership_chains"]) {
        reference(dict, "objects", &chain["source_object_id"]);
        for step in list(&chain["steps"]) {
            reference(dict, "objects", &step["object_id"]);
            reference(dict, "objects", &step["ruler_object_id"]);
            reference(dict, "signs", &step["sign_id"]);
            let domicile = reference(dict, "domiciles", &step["sign_id"]);
            assert_eq!(domicile["object_id"], step["ruler_object_id"]);
            assert_eq!(domicile["weight"], step["weight"]);
        }
    }
    for score in list(&geometry["house_scores"]) {
        for term in list(&score["terms"]) {
            reference(dict, "objects", &term["object_id"]);
            assert!(dict["score_factors"]
                .get(term["factor_code"].as_str().unwrap())
                .is_some());
        }
    }
    for kind in ["essential_dignities", "accidental_dignities"] {
        for dignity in list(&geometry[kind]) {
            reference(dict, "objects", &dignity["object_id"]);
            for rule in list(&dignity["rules"]) {
                let code = rule["code"].as_str().unwrap();
                if let Some(sign) = rule["source"]
                    .get("Essential")
                    .and_then(|v| v.get("sign_id"))
                {
                    let key = format!("{}:{}:{}", dignity["object_id"], sign, code);
                    assert!(dict["essential_rules"].get(key).is_some());
                } else {
                    assert!(dict["accidental_conditions"].get(code).is_some());
                }
            }
        }
    }
}

/// Client sans accès à PostgreSQL.
pub(super) fn assert_resolvable(facts: &Value) {
    assert_eq!(facts["contract_version"], "natal_facts_v1");
    assert_eq!(facts["precision"]["state"], "exact");
    let dict = &facts["dictionary"];
    assert_eq!(dict["units"]["longitude_deg"], "degree");
    assert_eq!(
        dict["units"]["apparent_speed_deg_per_day"],
        "degree_per_day"
    );
    assert_eq!(dict["units"]["altitude_m"], "metre");
    assert_eq!(list(&facts["positions"]).len(), 14);
    assert_eq!(list(&facts["house_cusps"]).len(), 12);
    for position in list(&facts["positions"]) {
        position_refs(dict, position);
    }
    cusp_refs(dict, facts);
    for aspect in list(&facts["aspects"]) {
        aspect_refs(dict, aspect);
    }
    for pair in list(&facts["structural_exclusions"]) {
        for id in list(pair) {
            reference(dict, "objects", id);
        }
    }
    assert_exclusions(facts);
    geometry_refs(dict, &facts["geometry"]);
    for score in list(&facts["geometry"]["house_scores"]) {
        for term in list(&score["terms"]) {
            evidence_refs(facts, term);
        }
    }
}

fn evidence_refs(facts: &Value, term: &Value) {
    let dict = &facts["dictionary"];
    for evidence in list(&term["references"]) {
        let (kind, value) = evidence.as_object().unwrap().iter().next().unwrap();
        match kind.as_str() {
            "Position" => {
                reference(dict, "objects", value);
            }
            "Domicile" => {
                reference(dict, "domiciles", value);
            }
            "HouseCusp" => {
                assert!(list(&facts["house_cusps"])
                    .iter()
                    .any(|c| c["house_number"] == *value));
            }
            "Aspect" => aspect_evidence(facts, value),
            "EssentialDignity" | "AccidentalDignity" => {
                let parts = list(value);
                reference(dict, "objects", &parts[0]);
                let collection = if kind == "EssentialDignity" {
                    "essential_dignities"
                } else {
                    "accidental_dignities"
                };
                assert!(list(&facts["geometry"][collection])
                    .iter()
                    .any(|d| d["object_id"] == parts[0]
                        && list(&d["rules"]).iter().any(|r| r["code"] == parts[1])));
            }
            _ => panic!("unknown evidence {kind}"),
        }
    }
}

fn assert_exclusions(facts: &Value) {
    let angles = facts["dictionary"]["angles"].as_object().unwrap();
    let mut expected = std::collections::BTreeSet::new();
    for angle in angles.values() {
        let opposite = angles
            .values()
            .find(|other| other["code"] == angle["opposite_angle_code"])
            .unwrap();
        let a = angle["chart_object_id"].as_i64().unwrap();
        let b = opposite["chart_object_id"].as_i64().unwrap();
        expected.insert((a.min(b), a.max(b)));
    }
    assert_eq!(expected.len(), 2);
    let actual: std::collections::BTreeSet<_> = list(&facts["structural_exclusions"])
        .iter()
        .map(|pair| {
            let pair = list(pair);
            (pair[0].as_i64().unwrap(), pair[1].as_i64().unwrap())
        })
        .collect();
    assert_eq!(actual, expected);
}

fn aspect_evidence(facts: &Value, value: &Value) {
    let dict = &facts["dictionary"];

    let parts = list(value);
    assert_eq!(parts.len(), 3);
    reference(dict, "objects", &parts[0]);
    reference(dict, "objects", &parts[1]);
    reference(dict, "aspects", &parts[2]);
    assert!(list(&facts["aspects"])
        .iter()
        .any(|a| a["aspect_id"] == parts[2]
            && ((a["source_chart_object_id"] == parts[0]
                && a["target_chart_object_id"] == parts[1])
                || (a["source_chart_object_id"] == parts[1]
                    && a["target_chart_object_id"] == parts[0]))));
}

fn cusp_refs(dict: &Value, facts: &Value) {
    for cusp in list(&facts["house_cusps"]) {
        reference(dict, "houses", &cusp["house_id"]);
        reference(dict, "signs", &cusp["sign_id"]);
        reference(dict, "objects", &cusp["ruler_object_id"]);
        let domicile = reference(dict, "domiciles", &cusp["sign_id"]);
        assert_eq!(domicile["object_id"], cusp["ruler_object_id"]);
    }
}
