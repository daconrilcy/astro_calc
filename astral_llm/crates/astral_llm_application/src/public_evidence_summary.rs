use astral_llm_domain::generation_response::{
    PublicDominantHouseEvidence, PublicEvidenceItem, PublicEvidenceSummary,
    PublicHouseAxisEvidence, PublicMajorAspectEvidence, PublicScoredHouseEvidence,
    PublicSensitivePositionEvidence,
};
use astral_llm_infra::CanonicalCatalog;
use serde_json::Value;

use crate::astro_label_humanizer::AstroLabelHumanizer;

const SCORE_SCALE_VERSION: &str = "evidence_strength_v1";

pub fn build_public_evidence_summary(
    data: &Value,
    language: &str,
    catalog: &CanonicalCatalog,
) -> Option<PublicEvidenceSummary> {
    let locale = AstroLabelHumanizer::locale_key(language).to_string();
    let dominant_houses = dominant_houses(data, &locale, catalog);
    let house_axes = house_axes(data, &locale, catalog);
    let sensitive_positions = sensitive_positions(data, &locale, catalog);
    let major_aspects = major_aspects(data, &locale, catalog);

    if dominant_houses.is_empty()
        && house_axes.is_empty()
        && sensitive_positions.is_empty()
        && major_aspects.is_empty()
    {
        return None;
    }

    Some(PublicEvidenceSummary {
        language: locale,
        score_scale_version: SCORE_SCALE_VERSION.into(),
        dominant_houses,
        house_axes,
        sensitive_positions,
        major_aspects,
    })
}

fn dominant_houses(
    data: &Value,
    locale: &str,
    catalog: &CanonicalCatalog,
) -> Vec<PublicDominantHouseEvidence> {
    first_array_at(
        data,
        &[
            "/chart_emphasis/dominant_houses",
            "/llm_payload/chart_emphasis/dominant_houses",
            "/dominant_houses",
            "/llm_payload/dominant_houses",
        ],
    )
    .into_iter()
    .flat_map(|items| items.iter())
    .filter_map(|item| {
        let house_number = u8_at(item, &["house_number", "house"])?;
        let score = f64_at(item, &["score"]).unwrap_or(0.0);
        let theme_code = string_at(item, &["theme_code", "theme"]);
        let theme_label = theme_code
            .as_deref()
            .and_then(|code| theme_label(catalog, locale, code));
        let (strength_code, strength_label) = strength(score, locale, catalog);
        Some(PublicDominantHouseEvidence {
            house_number,
            house_label: house_label(catalog, locale, house_number, theme_code.as_deref()),
            theme_code,
            theme_label,
            score,
            strength_code,
            strength_label,
            evidence: evidence_items(
                item.get("reason_details")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]),
                locale,
                catalog,
                Some(house_number),
            ),
        })
    })
    .collect()
}

fn house_axes(
    data: &Value,
    locale: &str,
    catalog: &CanonicalCatalog,
) -> Vec<PublicHouseAxisEvidence> {
    first_array_at(
        data,
        &["/house_axis_emphasis", "/llm_payload/house_axis_emphasis"],
    )
    .into_iter()
    .flat_map(|items| items.iter())
    .filter_map(|item| {
        let axis_code = string_at(item, &["axis_code", "axis"])?;
        let score = f64_at(item, &["axis_score", "score"]).unwrap_or(0.0);
        let primary_house_number = u8_at(item, &["primary_house", "primary_house_number"]);
        let primary_house_label = primary_house_number.map(|house| {
            house_label(
                catalog,
                locale,
                house,
                theme_code_for_house(data, house).as_deref(),
            )
        });
        let (strength_code, strength_label) = strength(score, locale, catalog);
        Some(PublicHouseAxisEvidence {
            axis_label: catalog
                .house_axis_label(locale, &axis_code)
                .map(|p| p.display_label.clone())
                .unwrap_or_else(|| axis_fallback(locale, &axis_code)),
            axis_code,
            primary_house_number,
            primary_house_label,
            score,
            strength_code,
            strength_label,
            houses: scored_axis_houses(item, data, locale, catalog),
            evidence: evidence_items(
                item.get("reason_details")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]),
                locale,
                catalog,
                primary_house_number,
            ),
        })
    })
    .collect()
}

fn sensitive_positions(
    data: &Value,
    locale: &str,
    catalog: &CanonicalCatalog,
) -> Vec<PublicSensitivePositionEvidence> {
    let mut positions = Vec::new();
    let paths = if data.pointer("/llm_payload/placements").is_some() {
        [
            "/llm_payload/placements/primary",
            "/llm_payload/placements/supporting",
        ]
    } else {
        ["/placements/primary", "/placements/supporting"]
    };
    for path in paths {
        if let Some(items) = data.pointer(path).and_then(Value::as_array) {
            for item in items {
                if let Some(position) = sensitive_position(item, locale, catalog) {
                    positions.push(position);
                }
            }
        }
    }
    positions
}

fn major_aspects(
    data: &Value,
    locale: &str,
    catalog: &CanonicalCatalog,
) -> Vec<PublicMajorAspectEvidence> {
    first_array_at(
        data,
        &[
            "/llm_payload/dynamics/major_aspects",
            "/dynamics/major_aspects",
            "/major_aspects",
        ],
    )
    .into_iter()
    .flat_map(|items| items.iter())
    .filter_map(|item| major_aspect(item, locale, catalog))
    .collect()
}

fn evidence_items(
    reasons: &[Value],
    locale: &str,
    catalog: &CanonicalCatalog,
    default_house: Option<u8>,
) -> Vec<PublicEvidenceItem> {
    reasons
        .iter()
        .filter_map(|reason| evidence_item(reason, locale, catalog, default_house))
        .collect()
}

fn evidence_item(
    reason: &Value,
    locale: &str,
    catalog: &CanonicalCatalog,
    default_house: Option<u8>,
) -> Option<PublicEvidenceItem> {
    let reason_code = string_at(reason, &["reason_code", "code", "kind_code"])?;
    let object_code = string_at(reason, &["object_code", "object", "chart_object"]);
    let house_number = u8_at(reason, &["house_number", "house"]).or(default_house);
    let dignity_code = string_at(reason, &["dignity_type", "dignity_code"]);
    let kind_code = public_kind_code(&reason_code, dignity_code.as_deref());
    let label = match reason_code.as_str() {
        "object_in_house" => {
            let object = object_code.as_deref()?;
            let house = house_number?;
            object_in_house_label(catalog, locale, object, house)
        }
        "multiple_objects" | "sign_house_cluster" | "cluster" | "cluster_participant" => {
            let base = term_label(catalog, locale, "multiple_objects")?;
            match (locale, house_number) {
                ("fr", Some(h)) => format!("{base} en maison {}", roman_house(h)),
                ("es", Some(h)) => format!("{base} en casa {}", roman_house(h)),
                ("de", Some(h)) => format!("{base} in Haus {}", roman_house(h)),
                (_, Some(h)) => format!("{base} in house {}", roman_house(h)),
                _ => base,
            }
        }
        "essential_dignity" => dignity_label(
            catalog,
            locale,
            object_code.as_deref(),
            dignity_code.as_deref(),
        )?,
        other if ["domicile", "detriment", "exaltation", "fall"].contains(&other) => {
            dignity_label(catalog, locale, object_code.as_deref(), Some(other))?
        }
        _ => return None,
    };
    Some(PublicEvidenceItem {
        kind_code,
        label,
        object_code,
        house_number,
        dignity_code,
    })
}

fn sensitive_position(
    item: &Value,
    locale: &str,
    catalog: &CanonicalCatalog,
) -> Option<PublicSensitivePositionEvidence> {
    let object_code = string_at(item, &["object_code"]).or_else(|| {
        string_at(item, &["object"]).and_then(|label| catalog.object_code_for_label("en", &label))
    })?;
    let sign_code = string_at(item, &["sign_code"]).or_else(|| {
        string_at(item, &["sign"]).and_then(|label| catalog.sign_code_for_label("en", &label))
    });
    let house_number = item
        .pointer("/house/number")
        .and_then(Value::as_u64)
        .and_then(|n| u8::try_from(n).ok())
        .or_else(|| u8_at(item, &["house_number", "house"]));
    Some(PublicSensitivePositionEvidence {
        object_label: object_label(catalog, locale, &object_code),
        object_code,
        sign_label: sign_code
            .as_deref()
            .map(|code| sign_label(catalog, locale, code)),
        sign_code,
        house_label: house_number.map(|house| house_label(catalog, locale, house, None)),
        house_number,
    })
}

fn major_aspect(
    item: &Value,
    locale: &str,
    catalog: &CanonicalCatalog,
) -> Option<PublicMajorAspectEvidence> {
    let objects = item.get("objects").and_then(Value::as_array);
    let source_object_code = string_at(item, &["source_object_code"]).or_else(|| {
        objects
            .and_then(|items| items.first())
            .and_then(Value::as_str)
            .and_then(|label| catalog.object_code_for_label("en", label))
    })?;
    let target_object_code = string_at(item, &["target_object_code"]).or_else(|| {
        objects
            .and_then(|items| items.get(1))
            .and_then(Value::as_str)
            .and_then(|label| catalog.object_code_for_label("en", label))
    })?;
    let aspect_code = string_at(item, &["aspect_code"]).or_else(|| {
        string_at(item, &["aspect"]).and_then(|label| aspect_code_from_phrase(catalog, &label))
    })?;
    let source_object_label = object_label(catalog, locale, &source_object_code);
    let target_object_label = object_label(catalog, locale, &target_object_code);
    let aspect_label = aspect_label(catalog, locale, &aspect_code);
    Some(PublicMajorAspectEvidence {
        label: aspect_phrase(
            locale,
            &source_object_label,
            &aspect_label,
            &target_object_label,
        ),
        source_object_code,
        source_object_label,
        target_object_code,
        target_object_label,
        aspect_code,
        aspect_label,
        orb_degrees: f64_at(item, &["orb_degrees", "orb_deg"]),
        quality_code: string_at(item, &["quality_code", "quality"])
            .map(|code| normalize_code(&code)),
        quality_label: string_at(item, &["quality_code", "quality"])
            .map(|code| normalize_code(&code))
            .and_then(|code| term_label(catalog, locale, &code)),
        phase_code: string_at(item, &["phase_code", "phase", "phase_state"])
            .map(|code| normalize_code(&code)),
        phase_label: string_at(item, &["phase_code", "phase", "phase_state"])
            .map(|code| normalize_code(&code))
            .and_then(|code| term_label(catalog, locale, &code)),
    })
}

fn scored_axis_houses(
    item: &Value,
    data: &Value,
    locale: &str,
    catalog: &CanonicalCatalog,
) -> Vec<PublicScoredHouseEvidence> {
    let mut houses = Vec::new();
    if let Some(items) = item.get("houses").and_then(Value::as_array) {
        for house_item in items {
            if let Some(house_number) = u8_at(house_item, &["house_number", "house"]) {
                let score = f64_at(house_item, &["score", "normalized_score"]).unwrap_or(0.0);
                let (strength_code, strength_label) = strength(score, locale, catalog);
                houses.push(PublicScoredHouseEvidence {
                    house_number,
                    house_label: house_label(
                        catalog,
                        locale,
                        house_number,
                        theme_code_for_house(data, house_number).as_deref(),
                    ),
                    score,
                    strength_code,
                    strength_label,
                });
            }
        }
    }
    if houses.is_empty() {
        for key in ["primary_house", "secondary_house"] {
            if let Some(house_number) = u8_at(item, &[key]) {
                let score_key = if key == "primary_house" {
                    "primary_score"
                } else {
                    "secondary_score"
                };
                let score = f64_at(item, &[score_key]).unwrap_or(0.0);
                let (strength_code, strength_label) = strength(score, locale, catalog);
                houses.push(PublicScoredHouseEvidence {
                    house_number,
                    house_label: house_label(
                        catalog,
                        locale,
                        house_number,
                        theme_code_for_house(data, house_number).as_deref(),
                    ),
                    score,
                    strength_code,
                    strength_label,
                });
            }
        }
    }
    houses
}

fn strength(score: f64, locale: &str, catalog: &CanonicalCatalog) -> (String, String) {
    let code = if score <= 0.0 {
        "none"
    } else if score >= 0.80 {
        "very_strong"
    } else if score >= 0.60 {
        "strong"
    } else if score >= 0.30 {
        "medium"
    } else if score >= 0.10 {
        "light"
    } else {
        "minimal"
    };
    let label = catalog
        .public_evidence_strength_label(SCORE_SCALE_VERSION, code, locale)
        .unwrap_or(code)
        .to_string();
    (code.into(), label)
}

fn house_label(
    catalog: &CanonicalCatalog,
    locale: &str,
    house_number: u8,
    theme_code: Option<&str>,
) -> String {
    let roman = roman_house(house_number);
    if let Some(label) = catalog.public_evidence_house_label(house_number, locale) {
        return label.to_string();
    }
    let theme = theme_code
        .and_then(|code| theme_label(catalog, locale, code))
        .or_else(|| {
            catalog
                .house_theme_label(locale, house_number)
                .map(|p| p.display_label.clone())
        });
    match (locale, theme) {
        ("fr", Some(theme)) => format!("Maison {roman} - {theme}"),
        ("es", Some(theme)) => format!("Casa {roman} - {theme}"),
        ("de", Some(theme)) => format!("Haus {roman} - {theme}"),
        (_, Some(theme)) => format!("House {roman} - {theme}"),
        ("fr", None) => format!("Maison {roman}"),
        ("es", None) => format!("Casa {roman}"),
        ("de", None) => format!("Haus {roman}"),
        _ => format!("House {roman}"),
    }
}

fn object_in_house_label(
    catalog: &CanonicalCatalog,
    locale: &str,
    object_code: &str,
    house: u8,
) -> String {
    let object = object_label(catalog, locale, object_code);
    match locale {
        "fr" => format!("{object} en maison {}", roman_house(house)),
        "es" => format!("{object} en casa {}", roman_house(house)),
        "de" => format!("{object} in Haus {}", roman_house(house)),
        _ => format!("{object} in house {}", roman_house(house)),
    }
}

fn dignity_label(
    catalog: &CanonicalCatalog,
    locale: &str,
    object_code: Option<&str>,
    dignity_code: Option<&str>,
) -> Option<String> {
    let object = object_code.map(|code| object_label(catalog, locale, code));
    let dignity_code = dignity_code.unwrap_or("essential_dignity");
    let dignity = lower_first(&term_label(catalog, locale, dignity_code)?);
    Some(match (locale, object) {
        ("fr", Some(object)) => format!("{object} en {dignity}"),
        ("es", Some(object)) => format!("{object} en {dignity}"),
        ("de", Some(object)) => format!("{object} in {dignity}"),
        (_, Some(object)) => format!("{object} in {dignity}"),
        _ => dignity,
    })
}

fn aspect_phrase(locale: &str, source: &str, aspect: &str, target: &str) -> String {
    match locale {
        "fr" => format!("{source} en {aspect} à {target}"),
        "es" => format!("{source} en {aspect} con {target}"),
        "de" => format!("{source} in {aspect} zu {target}"),
        _ => format!("{source} {aspect} {target}"),
    }
}

fn object_label(catalog: &CanonicalCatalog, locale: &str, code: &str) -> String {
    catalog
        .object_label(locale, code)
        .map(str::to_string)
        .unwrap_or_else(|| public_code_fallback(code))
}

fn sign_label(catalog: &CanonicalCatalog, locale: &str, code: &str) -> String {
    catalog
        .sign_label(locale, code)
        .map(str::to_string)
        .unwrap_or_else(|| public_code_fallback(code))
}

fn aspect_label(catalog: &CanonicalCatalog, locale: &str, code: &str) -> String {
    catalog
        .aspect_label(locale, code)
        .map(str::to_string)
        .unwrap_or_else(|| public_code_fallback(code))
}

fn theme_label(catalog: &CanonicalCatalog, locale: &str, code: &str) -> Option<String> {
    catalog
        .public_evidence_theme_label(code, locale)
        .map(str::to_string)
}

fn term_label(catalog: &CanonicalCatalog, locale: &str, code: &str) -> Option<String> {
    catalog
        .public_evidence_term_label(code, locale)
        .map(str::to_string)
}

fn public_kind_code(reason_code: &str, dignity_code: Option<&str>) -> String {
    match reason_code {
        "object_in_house" => "placement",
        "multiple_objects" | "sign_house_cluster" | "cluster" | "cluster_participant" => "cluster",
        "essential_dignity" => "essential_dignity",
        other if ["domicile", "detriment", "exaltation", "fall"].contains(&other) => {
            "essential_dignity"
        }
        _ if dignity_code.is_some() => "essential_dignity",
        _ => reason_code,
    }
    .into()
}

fn theme_code_for_house(data: &Value, house: u8) -> Option<String> {
    first_array_at(
        data,
        &[
            "/chart_emphasis/dominant_houses",
            "/llm_payload/chart_emphasis/dominant_houses",
            "/dominant_houses",
            "/llm_payload/dominant_houses",
        ],
    )
    .into_iter()
    .flat_map(|items| items.iter())
    .find(|item| u8_at(item, &["house_number", "house"]) == Some(house))
    .and_then(|item| string_at(item, &["theme_code", "theme"]))
}

fn aspect_code_from_phrase(catalog: &CanonicalCatalog, phrase: &str) -> Option<String> {
    for token in phrase.split_whitespace() {
        if let Some(code) = catalog.aspect_code_for_label("en", token) {
            return Some(code);
        }
    }
    None
}

fn axis_fallback(locale: &str, axis_code: &str) -> String {
    let readable = axis_code.replace('_', " ");
    match locale {
        "fr" => format!("Axe {readable}"),
        "es" => format!("Eje {readable}"),
        "de" => format!("Achse {readable}"),
        _ => format!("Axis {readable}"),
    }
}

fn first_array_at<'a>(data: &'a Value, paths: &[&str]) -> Vec<&'a Vec<Value>> {
    paths
        .iter()
        .find_map(|path| data.pointer(path).and_then(Value::as_array))
        .map(|items| vec![items])
        .unwrap_or_default()
}

fn string_at(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|key| value.get(*key).and_then(Value::as_str))
        .map(str::to_string)
}

fn f64_at(value: &Value, keys: &[&str]) -> Option<f64> {
    keys.iter()
        .find_map(|key| value.get(*key).and_then(Value::as_f64))
}

fn u8_at(value: &Value, keys: &[&str]) -> Option<u8> {
    keys.iter()
        .find_map(|key| value.get(*key).and_then(Value::as_u64))
        .and_then(|n| u8::try_from(n).ok())
}

fn normalize_code(raw: &str) -> String {
    raw.trim().to_lowercase().replace([' ', '-'], "_")
}

fn public_code_fallback(code: &str) -> String {
    code.split('_')
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_lowercase().collect::<String>() + chars.as_str(),
    }
}

fn roman_house(house: u8) -> &'static str {
    match house {
        1 => "I",
        2 => "II",
        3 => "III",
        4 => "IV",
        5 => "V",
        6 => "VI",
        7 => "VII",
        8 => "VIII",
        9 => "IX",
        10 => "X",
        11 => "XI",
        12 => "XII",
        _ => "?",
    }
}
