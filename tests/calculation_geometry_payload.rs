use super::scores::ScoreSetup;
use super::support::matrix;
use astral_calculator::domain::InterpretationSignalRow;
use astral_calculator::features::natal::payload::build::{
    build_candidate_payload, BasicPayloadBuilderInput,
};
use astral_calculator::features::natal::payload::validate::{
    has_current_rulership_references, is_current_basic_payload,
};
use astral_calculator::features::natal::signals::aggregate_basic_signals;
use std::collections::BTreeSet;

#[tokio::test]
async fn candidate_payload_keeps_all_evidence_when_editorial_selection_is_empty() {
    let scores = ScoreSetup::new().await;
    let case = matrix().remove(1);
    let input = scores.setup.input(&case).await;
    let domiciles = scores
        .setup
        .repo
        .domicile_ruler_references(input.reference_version_id)
        .await
        .unwrap();
    let axes = scores.setup.repo.house_axis_references().await.unwrap();
    let mut failures = Vec::new();
    for profile in &scores.setup.profiles {
        let chart = scores.chart(&case, profile).await;
        let build = |catalog| {
            build_candidate_payload(
                BasicPayloadBuilderInput {
                    chart_calculation_id: 1,
                    input: &input,
                    positions: &[],
                    signals: &[],
                    domicile_rulers: &domiciles,
                    house_axes: &axes,
                    lunar_phases: &scores.lunar,
                    accidental_conditions: &scores.conditions,
                    sect_affinities: &scores.affinities,
                    catalog,
                    language_code: "fr",
                },
                &chart,
                profile,
            )
            .unwrap()
        };
        let mount = |candidate_chart: &astral_calculator::domain::CalculatedChartFacts, candidate_profile: &astral_calculator::domain::CalculationProfileSnapshot| {
            build_candidate_payload(BasicPayloadBuilderInput {
                chart_calculation_id: 1, input: &input, positions: &[], signals: &[],
                domicile_rulers: &domiciles, house_axes: &axes, lunar_phases: &scores.lunar,
                accidental_conditions: &scores.conditions, sect_affinities: &scores.affinities,
                catalog: &scores.catalog, language_code: "en",
            }, candidate_chart, candidate_profile)
        };
        assert!(mount(&chart, profile).is_ok());
        let other_profile = scores
            .setup
            .profiles
            .iter()
            .find(|p| p.profile.id != profile.profile.id)
            .unwrap();
        let other_chart = scores.chart(&case, other_profile).await;
        assert!(mount(&chart, other_profile).is_err());
        let mut crossed = chart.clone();
        crossed.aspects = other_chart.aspects;
        assert!(mount(&crossed, profile).is_err());
        let mut removed = chart.clone();
        removed.aspects.pop().unwrap();
        assert!(mount(&removed, profile).is_err());
        removed.aspects.clear();
        assert!(mount(&removed, profile).is_err());
        for mutation in 0..5 {
            let mut corrupted = chart.clone();
            let fact = &mut corrupted.aspects[0];
            match mutation {
                0 => fact.source_object_code = "wrong".into(),
                1 => fact.orb_deg += 0.01,
                2 => fact.phase_state = "wrong".into(),
                3 => {
                    fact.calculation_notes_json.as_mut().unwrap()["orb_limit_deg"] =
                        serde_json::json!(999)
                }
                _ => {
                    fact.calculation_notes_json.as_mut().unwrap()["selected_rule_id"] =
                        serde_json::json!(-1)
                }
            }
            assert!(mount(&corrupted, profile).is_err());
        }
        let (payload, evidence) = build(&scores.catalog);
        assert_eq!(payload.positions.len(), 14);
        assert!(!payload.house_axis_emphasis.is_empty());
        for axis in &payload.house_axis_emphasis {
            for house in &axis.house_scores {
                let raw = evidence
                    .house_scores
                    .iter()
                    .find(|h| h.house_number == house.house_number)
                    .unwrap()
                    .total;
                let normalized = ((raw / scores.catalog.product_scoring.house_axis_full_score)
                    .clamp(0.0, 1.0)
                    * 10_000.0)
                    .round()
                    / 10_000.0;
                assert!((house.score - normalized).abs() < 1e-10);
                let mut angles = BTreeSet::new();
                for reason in &house.reason_details {
                    if reason.reason_code == "angle_in_house" {
                        assert!(
                            angles.insert(reason.angle_code.as_deref().unwrap()),
                            "angle counted twice"
                        );
                    }
                    if reason.reason_code == "object_in_house" {
                        assert!(!matches!(
                            reason.object_code.as_deref(),
                            Some("ascendant" | "descendant" | "mc" | "ic")
                        ));
                    }
                }
            }
        }
        let mut empty = scores.catalog.clone();
        empty.product_scoring.max_dominant_houses = 0;
        empty.product_scoring.max_dominant_signs = 0;
        empty.product_scoring.max_dominant_objects = 0;
        empty.product_scoring.max_active_signals = 0;
        empty.product_scoring.max_house_axis_emphasis = 0;
        let (unselected, complete) = build(&empty);
        assert!(unselected.chart_emphasis.dominant_houses.is_empty());
        assert!(unselected.chart_emphasis.dominant_signs.is_empty());
        assert!(unselected.chart_emphasis.dominant_objects.is_empty());
        assert!(unselected.house_axis_emphasis.is_empty());
        assert_eq!(
            serde_json::to_value(&evidence.house_scores).unwrap(),
            serde_json::to_value(&complete.house_scores).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&evidence.rulership_chains).unwrap(),
            serde_json::to_value(&complete.rulership_chains).unwrap()
        );
        assert_eq!(complete.rulership_chains.len(), 10);
        for language in ["fr", "en"] {
            let drafts = aggregate_basic_signals(&chart, &scores.catalog, language);
            let signals: Vec<_> = drafts
                .into_iter()
                .enumerate()
                .filter(|(_, s)| {
                    s.suppression_state == "active" || s.signal_key.starts_with("angle:")
                })
                .map(|(i, s)| InterpretationSignalRow {
                    id: i as i32 + 1,
                    signal_key: s.signal_key,
                    theme_code: s.theme_code,
                    title: s.title,
                    summary: s.summary,
                    priority_score: s.priority_score,
                    confidence_score: s.confidence_score,
                    payload_json: s.payload_json,
                })
                .collect();
            let (validated, _) = build_candidate_payload(
                BasicPayloadBuilderInput {
                    chart_calculation_id: 1,
                    input: &input,
                    positions: &chart.positions,
                    signals: &signals,
                    domicile_rulers: &domiciles,
                    house_axes: &axes,
                    lunar_phases: &scores.lunar,
                    accidental_conditions: &scores.conditions,
                    sect_affinities: &scores.affinities,
                    catalog: &scores.catalog,
                    language_code: language,
                },
                &chart,
                profile,
            )
            .unwrap();
            let selected = astral_calculator::astrology::rulership::selected_rulership_references(
                &chart.positions,
                profile,
                &domiciles,
            )
            .unwrap();
            assert!(has_current_rulership_references(&validated, &selected));
            let subset: Vec<_> = signals
                .iter()
                .filter(|s| !s.signal_key.starts_with("aspect:"))
                .cloned()
                .collect();
            let (filtered, filtered_evidence) = build_candidate_payload(
                BasicPayloadBuilderInput {
                    chart_calculation_id: 1,
                    input: &input,
                    positions: &chart.positions,
                    signals: &subset,
                    domicile_rulers: &domiciles,
                    house_axes: &axes,
                    lunar_phases: &scores.lunar,
                    accidental_conditions: &scores.conditions,
                    sect_affinities: &scores.affinities,
                    catalog: &scores.catalog,
                    language_code: language,
                },
                &chart,
                profile,
            )
            .unwrap();
            assert_eq!(
                serde_json::to_value(&evidence.house_scores).unwrap(),
                serde_json::to_value(&filtered_evidence.house_scores).unwrap()
            );
            assert!(signals.iter().any(|s| s.signal_key.starts_with("aspect:")));
            assert!(subset.iter().all(|s| !s.signal_key.starts_with("aspect:")));
            assert!(
                !is_current_basic_payload(
                    &validated,
                    &scores.catalog.projection_reason_definitions,
                    &axes
                ),
                "unenriched aspect signals must be rejected"
            );
            if !is_current_basic_payload(
                &filtered,
                &scores.catalog.projection_reason_definitions,
                &axes,
            ) {
                failures.push(format!("{} {language} placements", profile.profile.code));
            }
            assert!(is_current_basic_payload(
                &filtered,
                &scores.catalog.projection_reason_definitions,
                &axes
            ));
            let mut missing_chain = filtered.clone();
            let removed_source = missing_chain
                .rulership_context
                .rulership_chains
                .pop()
                .unwrap()
                .object_code;
            let mut missing_all = missing_chain.clone();
            missing_all
                .rulership_context
                .dispositor_links
                .retain(|l| l.object_code != removed_source);
            for final_ruler in &mut missing_all.rulership_context.final_dispositors {
                final_ruler.source_objects.retain(|s| s != &removed_source);
            }
            missing_all
                .rulership_context
                .final_dispositors
                .retain(|r| !r.source_objects.is_empty());
            for reception in &mut missing_all.rulership_context.mutual_receptions {
                reception.source_objects.retain(|s| s != &removed_source);
            }
            missing_all
                .rulership_context
                .mutual_receptions
                .retain(|r| !r.source_objects.is_empty());
            let mut duplicate_chain = filtered.clone();
            duplicate_chain
                .rulership_context
                .rulership_chains
                .push(filtered.rulership_context.rulership_chains[0].clone());
            let mut duplicate_link = filtered.clone();
            duplicate_link
                .rulership_context
                .dispositor_links
                .push(filtered.rulership_context.dispositor_links[0].clone());
            for broken in [missing_chain, missing_all, duplicate_chain, duplicate_link] {
                assert!(!is_current_basic_payload(
                    &broken,
                    &scores.catalog.projection_reason_definitions,
                    &axes
                ));
            }
            assert_eq!(filtered.angles.len(), 4);
            let mut missing = filtered.clone();
            missing.angles.remove(0);
            let mut replaced = filtered.clone();
            replaced.angles[0] = replaced.angles[1].clone();
            let mut appended = filtered.clone();
            appended.angles.push(appended.angles[0].clone());
            let mut angle_catalog = scores.catalog.clone();
            angle_catalog.product_scoring.max_active_signals = subset.len();
            let (mut contradictory, _) = build_candidate_payload(
                BasicPayloadBuilderInput {
                    chart_calculation_id: 1,
                    input: &input,
                    positions: &chart.positions,
                    signals: &subset,
                    domicile_rulers: &domiciles,
                    house_axes: &axes,
                    lunar_phases: &scores.lunar,
                    accidental_conditions: &scores.conditions,
                    sect_affinities: &scores.affinities,
                    catalog: &angle_catalog,
                    language_code: language,
                },
                &chart,
                profile,
            )
            .unwrap();
            assert!(is_current_basic_payload(
                &contradictory,
                &angle_catalog.projection_reason_definitions,
                &axes
            ));
            let angle_signal = contradictory
                .signals
                .iter_mut()
                .find(|s| s.signal_key.starts_with("angle:"))
                .expect("a real angle draft must be selected");
            let evidence = angle_signal.evidence.as_mut().expect("angle evidence");
            evidence["house_number"] = serde_json::json!(0);
            for damaged in [missing, replaced, appended, contradictory] {
                assert!(!is_current_basic_payload(
                    &damaged,
                    &scores.catalog.projection_reason_definitions,
                    &axes
                ));
            }
        }
    }
    assert!(failures.is_empty(), "invalid candidates: {failures:?}");
}
