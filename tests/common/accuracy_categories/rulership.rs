use super::{list, lookup, text};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

struct Chart<'a> {
    facts: &'a Value,
    dictionary: &'a Value,
}

impl<'a> Chart<'a> {
    fn position(&self, code: &str) -> &'a Value {
        list(&self.facts["positions"])
            .iter()
            .find(|p| p["object_code"] == code)
            .expect("missing position")
    }

    fn ruler(&self, sign: &Value) -> &'a Value {
        let domicile = lookup(self.dictionary, "domiciles", sign);
        lookup(self.dictionary, "objects", &domicile["object_id"])
    }

    fn sources(&self, sources: &Value, sign: &Value, school: &str) {
        let domicile = lookup(self.dictionary, "domiciles", sign);
        let ruler = self.ruler(sign);
        let sources = list(sources);
        assert_eq!(sources.len(), 1);
        let source = &sources[0];
        assert_eq!(source["object_code"], ruler["code"]);
        assert_eq!(source["weight"], domicile["weight"]);
        assert_eq!(source["astral_system_id"], domicile["profile_id"]);
        assert_eq!(source["astral_system_code"], school);
        assert_eq!(source["dignity_type"], "domicile");
        assert_eq!(source["is_primary"], true);
    }

    fn ruler_context(&self, context: &Value, school: &str) {
        let sign_code = text(&context["sign_code"]);
        let sign = self.dictionary["signs"]
            .as_object()
            .unwrap()
            .values()
            .find(|s| s["code"] == sign_code)
            .unwrap();
        let ruler = self.ruler(&sign["id"]);
        let code = text(&ruler["code"]);
        assert_eq!(context["ruler_object_code"], code);
        assert_eq!(context["ruler_object_codes"], serde_json::json!([code]));
        assert_eq!(
            context["ruler_position_signal_key"],
            format!("object_position:{code}")
        );
        let position = self.position(code);
        assert_eq!(context["ruler_house_number"], position["house_number"]);
        assert_eq!(context["ruler_sign_code"], position["sign_code"]);
        self.sources(&context["ruler_sources"], &sign["id"], school);
    }

    fn context_sign<'b>(&'b self, context: &'b Value) -> &'b str {
        match text(&context["source_kind"]) {
            "angle" => text(&self.position(text(&context["source_code"]))["sign_code"]),
            "dominant_sign" => text(&context["source_code"]),
            "dominant_house" => {
                let house: i64 = text(&context["source_code"])
                    .strip_prefix("house_")
                    .unwrap()
                    .parse()
                    .unwrap();
                let cusp = list(&self.facts["house_cusps"])
                    .iter()
                    .find(|c| c["house_number"] == house)
                    .unwrap();
                text(&lookup(self.dictionary, "signs", &cusp["sign_id"])["code"])
            }
            other => panic!("unexpected ruler source {other}"),
        }
    }

    fn path(&self, source: &str) -> (Vec<String>, &'static str) {
        let mut path = vec![source.to_owned()];
        loop {
            let current = path.last().unwrap();
            let sign = &self.position(current)["sign_id"];
            let next = text(&self.ruler(sign)["code"]).to_owned();
            let repeated = path.iter().position(|code| *code == next);
            path.push(next);
            if let Some(index) = repeated {
                let termination = match path.len() - 1 - index {
                    1 => "final_dispositor",
                    2 => "mutual_reception",
                    _ => "cycle",
                };
                return (path, termination);
            }
        }
    }
}

fn verify_graph(chart: &Chart<'_>, context: &Value, school: &str) {
    let chains = list(&context["rulership_chains"]);
    assert_eq!(chains.len(), 10);
    let mut sources = BTreeSet::new();
    let mut finals = BTreeMap::<String, BTreeSet<String>>::new();
    let mut mutual = BTreeMap::<Vec<String>, BTreeSet<String>>::new();
    for chain in chains {
        let source = text(&chain["object_code"]);
        assert!(sources.insert(source));
        let (path, termination) = chart.path(source);
        assert_eq!(chain["chain"], serde_json::json!(path));
        assert_eq!(chain["termination"], termination);
        match termination {
            "final_dispositor" => {
                finals
                    .entry(path.last().unwrap().clone())
                    .or_default()
                    .insert(source.to_owned());
            }
            "mutual_reception" => {
                let mut pair = vec![path[path.len() - 2].clone(), path[path.len() - 1].clone()];
                pair.sort();
                mutual.entry(pair).or_default().insert(source.to_owned());
            }
            _ => {}
        }
    }
    let mobile: BTreeSet<_> = list(&chart.facts["positions"])
        .iter()
        .filter(|position| !position["apparent_speed_deg_per_day"].is_null())
        .map(|position| text(&position["object_code"]))
        .collect();
    assert_eq!(sources, mobile);
    let links = list(&context["dispositor_links"]);
    assert_eq!(links.len(), sources.len());
    let mut linked = BTreeSet::new();
    for link in links {
        let source = text(&link["object_code"]);
        assert!(sources.contains(source) && linked.insert(source));
        let position = chart.position(source);
        let ruler = chart.ruler(&position["sign_id"]);
        let code = text(&ruler["code"]);
        assert_eq!(link["object_sign_code"], position["sign_code"]);
        assert_eq!(link["dispositor_object_code"], code);
        let signal = text(&link["dispositor_signal_key"]);
        let sign = text(&position["sign_code"]);
        assert!(
            signal == format!("object_position:{code}")
                || signal == format!("dignity:{code}:domicile:{sign}"),
            "unexpected dispositor signal {signal}"
        );
        chart.sources(&link["ruler_sources"], &position["sign_id"], school);
    }
    let actual_finals: BTreeMap<_, _> = list(&context["final_dispositors"])
        .iter()
        .map(|v| {
            (
                text(&v["object_code"]).to_owned(),
                string_set(&v["source_objects"]),
            )
        })
        .collect();
    let actual_mutual: BTreeMap<_, _> = list(&context["mutual_receptions"])
        .iter()
        .map(|v| {
            (
                list(&v["object_codes"])
                    .iter()
                    .map(|c| text(c).to_owned())
                    .collect::<Vec<_>>(),
                string_set(&v["source_objects"]),
            )
        })
        .collect();
    assert_eq!(actual_finals, finals);
    assert_eq!(actual_mutual, mutual);
}

fn string_set(value: &Value) -> BTreeSet<String> {
    list(value).iter().map(|v| text(v).to_owned()).collect()
}

fn verify_evidence_chains(chart: &Chart<'_>) {
    let chains = list(&chart.facts["geometry"]["rulership_chains"]);
    assert_eq!(chains.len(), 10);
    let mut seen = BTreeSet::new();
    for chain in chains {
        let source = lookup(chart.dictionary, "objects", &chain["source_object_id"]);
        let code = text(&source["code"]);
        assert!(seen.insert(code));
        let (path, termination) = chart.path(code);
        let steps = list(&chain["steps"]);
        assert_eq!(steps.len() + 1, path.len());
        for (index, step) in steps.iter().enumerate() {
            let position = chart.position(&path[index]);
            let domicile = lookup(chart.dictionary, "domiciles", &position["sign_id"]);
            assert_eq!(step["object_id"], position["chart_object_id"]);
            assert_eq!(step["sign_id"], position["sign_id"]);
            assert_eq!(step["ruler_object_id"], domicile["object_id"]);
            assert_eq!(step["weight"], domicile["weight"]);
        }
        let index = path.iter().position(|c| c == path.last().unwrap()).unwrap();
        let kind = match termination {
            "final_dispositor" => "SelfRulership",
            "mutual_reception" => "MutualReception",
            _ => "Cycle",
        };
        assert_eq!(chain["termination"][kind]["index"], index);
    }
}

pub(super) fn verify(school: &str, facts: &Value, audit: &Value) {
    let chart = Chart {
        facts,
        dictionary: &facts["dictionary"],
    };
    let context = &audit["rulership_context"];
    for key in ["ascendant_ruler", "descendant_ruler", "mc_ruler"] {
        let ruler = &context[key];
        assert_eq!(text(&ruler["sign_code"]), chart.context_sign(ruler));
        chart.ruler_context(ruler, school);
    }
    for key in ["dominant_house_rulers", "dominant_sign_rulers"] {
        for ruler in list(&context[key]) {
            assert_eq!(text(&ruler["sign_code"]), chart.context_sign(ruler));
            chart.ruler_context(ruler, school);
        }
    }
    verify_graph(&chart, context, school);
    verify_evidence_chains(&chart);
}
