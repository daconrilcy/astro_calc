mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::sync::OnceLock;

use jsonschema::JSONSchema;
use serde_json::{json, Value};

use astral_calculator::bootstrap::db::connect_from_env;
use astral_calculator::domain::{
    AccidentalDignityConditionReference, AnglePointReference, BasicPayload,
    EssentialDignityRuleReference, HouseAxisReference, HouseReference, MotionStateReference,
    ProjectionLabelDefinition, ProjectionReasonDefinition,
};
use astral_calculator::engine::projection::{
    build_llm_projection_natal_v1, is_active_major_aspect_signal, LlmProjectionBuildContext,
    LlmProjectionProfile,
};
use astral_calculator::infra::db::projection_repository::ProjectionRepository;
use common::natal_catalog::test_catalog;

const V14_GOLDEN: &str = "../tests/golden/natal_payload_v14_paris_1990.json";
const LLM_SCHEMA: &str = "../contracts/calculator/llm_projection_natal_v1.schema.json";
const LLM_GOLDEN_COMPACT: &str = "../tests/golden/llm_projection_natal_v1_paris_1990_compact.json";
const LLM_GOLDEN_STANDARD: &str =
    "../tests/golden/llm_projection_natal_v1_paris_1990_standard.json";
const LLM_GOLDEN_RICH: &str = "../tests/golden/llm_projection_natal_v1_paris_1990_rich.json";
const PROJECTION_LABELS_JSON: &str =
    include_str!("../json_db/astral_projection_label_definitions.json");
const HOUSE_AXIS_DEFINITIONS_JSON: &str =
    include_str!("../json_db/astral_house_axis_definitions.json");
const HOUSE_AXIS_MEMBERS_JSON: &str = include_str!("../json_db/astral_house_axis_members.json");
const HOUSES_JSON: &str = include_str!("../json_db/astral_houses.json");
const ANGLE_POINTS_JSON: &str = include_str!("../json_db/astral_angle_points.json");
const MOTION_STATES_JSON: &str = include_str!("../json_db/astral_object_motion_states.json");
const ACCIDENTAL_CONDITIONS_JSON: &str =
    include_str!("../json_db/astral_accidental_dignity_condition_definitions.json");

fn load_v14_golden() -> BasicPayload {
    let raw = fs::read_to_string(V14_GOLDEN).expect("v14 golden");
    serde_json::from_str(&raw).expect("v14 golden json")
}

fn validate_schema(value: &Value, schema_path: &str) -> Vec<String> {
    let schema_raw = fs::read_to_string(schema_path).expect("schema file");
    let schema_json: Value = serde_json::from_str(&schema_raw).expect("schema json");
    let compiled = JSONSchema::options()
        .compile(&schema_json)
        .expect("compile schema");
    compiled
        .validate(value)
        .err()
        .map(|errors| errors.map(|e| e.to_string()).collect())
        .unwrap_or_default()
}

fn projection_context() -> LlmProjectionBuildContext<'static> {
    static REASON_DEFINITIONS: OnceLock<Vec<ProjectionReasonDefinition>> = OnceLock::new();
    static LABEL_DEFINITIONS: OnceLock<Vec<ProjectionLabelDefinition>> = OnceLock::new();
    static HOUSE_REFERENCES: OnceLock<Vec<HouseReference>> = OnceLock::new();
    static HOUSE_AXES: OnceLock<Vec<HouseAxisReference>> = OnceLock::new();
    static ANGLE_POINTS: OnceLock<Vec<AnglePointReference>> = OnceLock::new();
    static MOTION_STATES: OnceLock<Vec<MotionStateReference>> = OnceLock::new();
    static ACCIDENTAL_CONDITIONS: OnceLock<Vec<AccidentalDignityConditionReference>> =
        OnceLock::new();
    static ESSENTIAL_DIGNITIES: OnceLock<Vec<EssentialDignityRuleReference>> = OnceLock::new();
    LlmProjectionBuildContext {
        birth_location_label: "Paris, France",
        language_code: "en",
        zodiac_label: "Tropical",
        coordinate_label: "Geocentric",
        house_system_label: "Placidus",
        house_axes: HOUSE_AXES.get_or_init(house_axes_from_seed),
        projection_reason_definitions: REASON_DEFINITIONS
            .get_or_init(|| test_catalog().projection_reason_definitions),
        projection_label_definitions: LABEL_DEFINITIONS
            .get_or_init(projection_label_definitions_from_seed),
        house_references: HOUSE_REFERENCES.get_or_init(house_references_from_seed),
        angle_points: ANGLE_POINTS.get_or_init(angle_points_from_seed),
        motion_states: MOTION_STATES.get_or_init(motion_states_from_seed),
        accidental_condition_definitions: ACCIDENTAL_CONDITIONS
            .get_or_init(accidental_conditions_from_seed),
        essential_dignity_rules: ESSENTIAL_DIGNITIES
            .get_or_init(|| test_catalog().essential_dignity_rules),
    }
}

fn load_profile_from_db(
    level: &str,
) -> astral_calculator::engine::projection::LlmProjectionProfile {
    static PROFILE_CACHE: OnceLock<Result<BTreeMap<String, LlmProjectionProfile>, String>> =
        OnceLock::new();

    let profiles = PROFILE_CACHE.get_or_init(|| {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("tokio runtime");
        runtime.block_on(async {
            let pool = connect_from_env().await.map_err(|error| {
                format!(
                    "DATABASE_URL and PostgreSQL are required for engine_contract_tests: {error}"
                )
            })?;
            let repository = ProjectionRepository::new(pool);
            let mut profiles = BTreeMap::new();
            for level in ["compact", "standard", "rich", "expert"] {
                let profile = repository
                    .llm_projection_profile("llm_projection_natal_v1", level)
                    .await
                    .map_err(|error| {
                        format!(
                            "llm projection profile {level} must exist for engine_contract_tests: {error}"
                        )
                    })?;
                profiles.insert(level.to_string(), profile);
            }
            Ok(profiles)
        })
    });

    match profiles {
        Ok(profiles) => profiles
            .get(level)
            .cloned()
            .unwrap_or_else(|| panic!("missing cached llm projection profile for level {level}")),
        Err(message) => panic!("{message}"),
    }
}

fn build_level(level: &str) -> Value {
    let payload = load_v14_golden();
    let profile = load_profile_from_db(level);
    let projection = build_llm_projection_natal_v1(&payload, &profile, &projection_context())
        .expect("llm projection build must succeed for engine_contract_tests");
    serde_json::to_value(projection).expect("projection json")
}

fn local_projection_profile() -> LlmProjectionProfile {
    LlmProjectionProfile {
        contract_version: "llm_projection_natal_v1".to_string(),
        level_code: "rich".to_string(),
        max_keywords_per_item: 5,
        max_core_placements: 3,
        max_supporting_placements: 3,
        max_dominant_signs: 3,
        max_dominant_houses: 3,
        max_dominant_objects: 3,
        max_house_axes: 3,
        max_aspects: 3,
        max_background_placements: 3,
        max_accidental_conditions_per_object: 3,
        include_accidental_conditions: true,
        include_rulership_details: true,
        include_minor_evidence: true,
        include_degrees: true,
        include_scores: true,
    }
}

fn assert_no_underscore_strings(values: &[Value], label: &str) {
    for value in values {
        let text = value.as_str().expect(label);
        assert!(
            !text.contains('_'),
            "{label} must not contain snake_case fallback: {text}"
        );
    }
}

fn seed_rows(json: &str) -> Vec<Value> {
    serde_json::from_str::<Value>(json)
        .expect("seed json")
        .get("data")
        .and_then(Value::as_array)
        .expect("seed data array")
        .clone()
}

fn projection_label_definitions_from_seed() -> Vec<ProjectionLabelDefinition> {
    seed_rows(PROJECTION_LABELS_JSON)
        .into_iter()
        .map(|row| ProjectionLabelDefinition {
            label_family: row["label_family"]
                .as_str()
                .expect("label_family")
                .to_string(),
            label_code: row["label_code"].as_str().expect("label_code").to_string(),
            label_template_en: row["label_template_en"]
                .as_str()
                .expect("label_template_en")
                .to_string(),
            is_active: row["is_active"].as_bool().expect("is_active"),
            sort_order: row["sort_order"].as_i64().expect("sort_order") as i32,
        })
        .collect()
}

fn house_references_from_seed() -> Vec<HouseReference> {
    seed_rows(HOUSES_JSON)
        .into_iter()
        .map(|row| HouseReference {
            id: row["id"].as_i64().expect("id") as i32,
            number: row["number"].as_i64().expect("number") as i32,
            name: row["name"].as_str().expect("name").to_string(),
            theme_code: row["theme_code"].as_str().expect("theme_code").to_string(),
            modality_code: None,
            modality_label: None,
            accidental_strength: None,
            modality_priority_delta: None,
            interpretation_weight: None,
        })
        .collect()
}

fn house_axes_from_seed() -> Vec<HouseAxisReference> {
    let houses_by_id = seed_rows(HOUSES_JSON)
        .into_iter()
        .map(|house| {
            (
                house["id"].as_i64().expect("house id") as i32,
                (
                    house["number"].as_i64().expect("house number") as i32,
                    house["theme_code"]
                        .as_str()
                        .expect("theme_code")
                        .to_string(),
                ),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let members = seed_rows(HOUSE_AXIS_MEMBERS_JSON);

    let mut axes = seed_rows(HOUSE_AXIS_DEFINITIONS_JSON)
        .into_iter()
        .map(|axis| {
            let axis_id = axis["id"].as_i64().expect("axis id") as i32;
            let member = members
                .iter()
                .find(|member| {
                    if member["axis_id"].as_i64().expect("member axis_id") as i32 != axis_id {
                        return false;
                    }
                    let house_a_id = member["house_id"].as_i64().expect("house_id") as i32;
                    let house_b_id = member["opposite_house_id"]
                        .as_i64()
                        .expect("opposite_house_id") as i32;
                    let house_a_number = houses_by_id
                        .get(&house_a_id)
                        .unwrap_or_else(|| panic!("missing house reference for id {house_a_id}"))
                        .0;
                    let house_b_number = houses_by_id
                        .get(&house_b_id)
                        .unwrap_or_else(|| panic!("missing house reference for id {house_b_id}"))
                        .0;
                    house_a_number < house_b_number
                })
                .unwrap_or_else(|| {
                    panic!("missing canonical house axis member for axis id {axis_id}")
                });
            let house_a_id = member["house_id"].as_i64().expect("house_id") as i32;
            let house_b_id = member["opposite_house_id"]
                .as_i64()
                .expect("opposite_house_id") as i32;
            let (house_a_number, theme_a_code) = houses_by_id
                .get(&house_a_id)
                .cloned()
                .unwrap_or_else(|| panic!("missing house reference for id {house_a_id}"));
            let (house_b_number, theme_b_code) = houses_by_id
                .get(&house_b_id)
                .cloned()
                .unwrap_or_else(|| panic!("missing house reference for id {house_b_id}"));

            HouseAxisReference {
                axis_code: axis["key"].as_str().expect("axis key").to_string(),
                house_a_number,
                house_b_number,
                theme_a_code,
                theme_b_code,
                label: axis["title"].as_str().expect("axis title").to_string(),
                description: axis["summary"].as_str().expect("axis summary").to_string(),
            }
        })
        .collect::<Vec<_>>();
    axes.sort_by_key(|axis| axis.house_a_number);
    axes
}

fn angle_points_from_seed() -> Vec<AnglePointReference> {
    seed_rows(ANGLE_POINTS_JSON)
        .into_iter()
        .map(|row| {
            let code = row["code"].as_str().expect("code");
            let (chart_object_code, chart_object_name, sort_order) = match code {
                "asc" => ("ascendant", "Ascendant", 1),
                "dsc" => ("descendant", "Descendant", 2),
                "mc" => ("mc", "Midheaven", 3),
                "ic" => ("ic", "IC", 4),
                other => (other, other, 99),
            };
            AnglePointReference {
                id: row["id"].as_i64().expect("id") as i32,
                code: code.to_string(),
                short_label: row["short_label"]
                    .as_str()
                    .expect("short_label")
                    .to_string(),
                full_name: row["full_name"].as_str().expect("full_name").to_string(),
                axis: row["axis"].as_str().expect("axis").to_string(),
                opposite_angle_code: row["opposite_angle_code"].as_str().map(str::to_string),
                associated_house: row["associated_house"].as_i64().expect("associated_house")
                    as i32,
                description: row["description"]
                    .as_str()
                    .expect("description")
                    .to_string(),
                chart_object_id: row["id"].as_i64().expect("id") as i32,
                chart_object_code: chart_object_code.to_string(),
                chart_object_name: chart_object_name.to_string(),
                chart_object_sort_order: sort_order,
            }
        })
        .collect()
}

fn motion_states_from_seed() -> Vec<MotionStateReference> {
    seed_rows(MOTION_STATES_JSON)
        .into_iter()
        .map(|row| MotionStateReference {
            id: row["id"].as_i64().expect("id") as i32,
            code: row["code"].as_str().expect("code").to_string(),
            label: row["label"].as_str().expect("label").to_string(),
            motion_family: row["motion_family"]
                .as_str()
                .expect("motion_family")
                .to_string(),
        })
        .collect()
}

fn accidental_conditions_from_seed() -> Vec<AccidentalDignityConditionReference> {
    seed_rows(ACCIDENTAL_CONDITIONS_JSON)
        .into_iter()
        .map(|row| AccidentalDignityConditionReference {
            condition_code: row["condition_code"]
                .as_str()
                .expect("condition_code")
                .to_string(),
            condition_family: row["condition_family"]
                .as_str()
                .expect("condition_family")
                .to_string(),
            label: row["label"].as_str().expect("label").to_string(),
            polarity: row["polarity"].as_str().expect("polarity").to_string(),
            strength_score: row["strength_score"].as_f64().expect("strength_score"),
            score_delta: row["score_delta"].as_f64().expect("score_delta"),
            description: row["description"]
                .as_str()
                .expect("description")
                .to_string(),
        })
        .collect()
}

fn top_level_keys(value: &Value) -> BTreeSet<String> {
    value.as_object().expect("object").keys().cloned().collect()
}

fn assert_compact_profile_rules(value: &Value) {
    assert!(value["core_identity"]["ascendant"]
        .get("ruler")
        .is_none_or(|r| r.is_null()));
    assert_eq!(value["relationship_network"].as_object().unwrap().len(), 0);
    assert_eq!(
        value["strengths"]["accidental_conditions"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert!(!value.to_string().contains("overall_score"));
}

fn assert_no_technical_ids(value: &Value) {
    const FORBIDDEN_KEYS: &[&str] = &[
        "signal_key",
        "source_weight",
        "priority_score",
        "confidence_score",
        "aggregation_group",
        "evidence",
        "chart_object_id",
        "reference_version_id",
        "product_code",
        "context_key",
        "source_kind",
        "source_code",
        "ruler_sources",
        "ruler_object_code",
        "ruler_position_signal_key",
        "ruler_house_number",
        "ruler_sign_code",
        "interpretive_role",
        "astral_system_id",
        "astral_system_code",
        "dispositor_signal_key",
        "axis_code",
        "theme_codes",
        "source_signal_keys",
        "source_context_keys",
        "polarity_balance",
        "axis_score",
        "slot",
        "primary_signal_keys",
        "secondary_slot_candidates",
        "source_signal_keys",
    ];
    const FORBIDDEN_SUFFIXES: &[&str] = &["_id", "_code"];

    fn walk(node: &Value, path: &str, forbidden_keys: &[&str], forbidden_suffixes: &[&str]) {
        match node {
            Value::Object(map) => {
                for (key, child) in map {
                    let child_path = if path.is_empty() {
                        key.clone()
                    } else {
                        format!("{path}.{key}")
                    };
                    if forbidden_keys.contains(&key.as_str()) {
                        panic!("forbidden technical key {child_path}");
                    }
                    for suffix in forbidden_suffixes {
                        if key.ends_with(suffix) {
                            panic!("forbidden technical key {child_path}");
                        }
                    }
                    walk(child, &child_path, forbidden_keys, forbidden_suffixes);
                }
            }
            Value::Array(items) => {
                for (index, child) in items.iter().enumerate() {
                    walk(
                        child,
                        &format!("{path}[{index}]"),
                        forbidden_keys,
                        forbidden_suffixes,
                    );
                }
            }
            _ => {}
        }
    }
    walk(value, "", FORBIDDEN_KEYS, FORBIDDEN_SUFFIXES);
}

fn assert_no_language_or_tone(value: &Value) {
    let serialized = value.to_string().to_ascii_lowercase();
    for token in ["target_language", "\"tone\"", "prompt", "writing_guidance"] {
        assert!(
            !serialized.contains(token),
            "llm_payload must not contain {token}"
        );
    }
}

fn placement_object_names(group: &Value) -> Vec<String> {
    ["primary", "supporting", "background"]
        .iter()
        .flat_map(|bucket| {
            group[*bucket]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|entry| entry["object"].as_str().map(str::to_string))
        })
        .collect()
}

mod engine_contract_cases;
