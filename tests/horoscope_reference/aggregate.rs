use serde_json::{json, Value};

fn daily_markers() -> [(&'static str, &'static str); 3] {
    [
        ("morning", "Le carnet du matin reste ouvert."),
        ("afternoon", "Le rendez-vous de l'après-midi est confirmé."),
        ("evening", "La conversation du soir peut reprendre."),
    ]
}

fn period_markers() -> [(&'static str, &'static str); 7] {
    [
        ("2026-06-07", "Une note accompagne le premier jour."),
        ("2026-06-08", "Une question accompagne le deuxième jour."),
        ("2026-06-09", "Un échange accompagne le troisième jour."),
        ("2026-06-10", "Une pause accompagne le quatrième jour."),
        ("2026-06-11", "Un bilan accompagne le cinquième jour."),
        ("2026-06-12", "Un accord accompagne le sixième jour."),
        ("2026-06-13", "Un projet accompagne le dernier jour."),
    ]
}

pub fn mark_response(response: &mut Value, daily: bool) {
    let (field, markers): (&str, Vec<_>) = if daily {
        ("slots", daily_markers().to_vec())
    } else {
        ("daily_timeline", period_markers().to_vec())
    };
    let entries = response[field].as_array_mut().unwrap();
    assert_eq!(entries.len(), markers.len());
    for (entry, (_, marker)) in entries.iter_mut().zip(markers) {
        let text = entry["text"].as_str().unwrap();
        entry["text"] = json!(format!("{text} {marker}"));
    }
}

pub fn check_response(response: &Value, daily: bool) {
    let (field, key, markers): (&str, &str, Vec<_>) = if daily {
        ("slots", "slot_code", daily_markers().to_vec())
    } else {
        ("daily_timeline", "date", period_markers().to_vec())
    };
    let entries = response[field].as_array().unwrap();
    assert_eq!(entries.len(), markers.len());
    for (entry, (identity, marker)) in entries.iter().zip(markers) {
        assert_eq!(entry[key], identity);
        assert!(
            entry["text"].as_str().unwrap().contains(marker),
            "{identity}: {marker}"
        );
    }
}
