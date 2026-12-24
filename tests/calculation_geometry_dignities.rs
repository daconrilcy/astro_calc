use super::scores::ScoreSetup;
use super::support::{matrix, relocate};
use astral_calculator::astrology::ephemeris::EphemerisEngine;
use astral_calculator::astrology::profile::ProfileContext;
use astral_calculator::domain::GeometricDignitySource;
use std::collections::BTreeSet;

#[tokio::test]
async fn classical_and_accidental_dignities_cover_the_full_matrix() {
    let scores = ScoreSetup::new().await;
    assert_eq!(scores.catalog.essential_dignity_rules.len(), 38);
    let mut essential_counts = [0; 2];
    let mut accidental_counts = [0; 2];
    for case in matrix() {
        let mut input = scores.setup.input(&case).await;
        for system in ["placidus", "whole_sign", "equal", "porphyry"] {
            let house_id = scores
                .setup
                .repo
                .house_system_id_by_code(system)
                .await
                .unwrap();
            input.house_system_id = house_id;
            let system_ref = scores.setup.repo.house_system(house_id).await.unwrap();
            for (index, profile) in scores.setup.profiles.iter().enumerate() {
                let chart = scores
                    .setup
                    .engine
                    .calculate_profile_chart(
                        &input,
                        &scores.setup.context.chart_objects,
                        &scores.setup.context.aspect_definitions,
                        Some(&system_ref),
                        &scores.setup.context.references,
                        profile,
                        ProfileContext::Natal,
                    )
                    .unwrap();
                let evidence = scores.evidence(&chart, profile).unwrap();
                assert_eq!(evidence.essential_dignities.len(), 10);
                assert_eq!(evidence.accidental_dignities.len(), 10);
                for d in &evidence.essential_dignities {
                    let position = chart
                        .positions
                        .iter()
                        .find(|p| p.chart_object_id == d.object_id)
                        .unwrap();
                    let classic = matches!(
                        position.object_code.as_str(),
                        "sun" | "moon" | "mercury" | "venus" | "mars" | "jupiter" | "saturn"
                    );
                    assert_eq!(d.applicable, classic);
                    let expected: BTreeSet<_> = scores
                        .catalog
                        .essential_dignity_rules
                        .iter()
                        .filter(|r| {
                            r.object_code == position.object_code
                                && r.sign_code == position.sign_code
                        })
                        .map(|r| r.dignity_type.as_str())
                        .collect();
                    let actual: BTreeSet<_> = d.rules.iter().map(|r| r.code.as_str()).collect();
                    assert_eq!(actual.len(), d.rules.len());
                    assert_eq!(actual, expected, "{} {}", case.code, position.object_code);
                    for rule in &d.rules {
                        assert!(matches!(
                            rule.code.as_str(),
                            "domicile" | "exaltation" | "detriment" | "fall"
                        ));
                        let weight = profile
                            .profile
                            .score_parameters
                            .essential_weights
                            .iter()
                            .find(|w| w.essential_type_code.as_deref() == Some(&rule.code))
                            .unwrap();
                        assert!(rule.strength.is_finite() && weight.score_value.is_finite());
                        assert!(
                            matches!(rule.source, GeometricDignitySource::Essential { sign_id } if sign_id == position.sign_id)
                        );
                        assert_eq!(
                            rule.weight.as_ref().unwrap().essential_type_code.as_deref(),
                            Some(rule.code.as_str())
                        );
                    }
                    essential_counts[index] += d.rules.len();
                }
                for d in &evidence.accidental_dignities {
                    assert!(d.applicable);
                    assert!(chart
                        .positions
                        .iter()
                        .any(|p| p.chart_object_id == d.object_id));
                    let mut keys = BTreeSet::new();
                    for rule in &d.rules {
                        assert!(keys.insert(rule.code.as_str()));
                        let condition = scores
                            .conditions
                            .iter()
                            .find(|c| c.condition_code == rule.code)
                            .unwrap();
                        assert_eq!(rule.score_delta, Some(condition.score_delta));
                        assert!(rule.strength.is_finite());
                        check_condition_source(&scores, &chart, d.object_id, &rule.source);
                    }
                    let score = d.score.as_ref().unwrap();
                    let parameters = &profile.profile.score_parameters.accidental_parameters;
                    assert_eq!(score.baseline, parameters.overall_score_baseline);
                    assert_eq!(score.minimum, parameters.overall_score_min);
                    assert_eq!(score.maximum, parameters.overall_score_max);
                    let delta: f64 = d.rules.iter().map(|r| r.score_delta.unwrap()).sum();
                    assert!((score.delta_sum - delta).abs() < 1e-10);
                    assert!(
                        (score.total
                            - (score.baseline + delta).clamp(score.minimum, score.maximum))
                        .abs()
                            < 1e-10
                    );
                    accidental_counts[index] += 1;
                }
            }
        }
    }
    assert_eq!(essential_counts, [92, 92]);
    assert_eq!(accidental_counts, [320, 320]);
}

fn check_condition_source(
    scores: &ScoreSetup,
    chart: &astral_calculator::domain::CalculatedChartFacts,
    object: i32,
    source: &GeometricDignitySource,
) {
    let position = chart
        .positions
        .iter()
        .find(|p| p.chart_object_id == object)
        .unwrap();
    match source {
        GeometricDignitySource::HouseModality {
            house_number,
            modality,
        } => {
            assert_eq!(position.house_number, Some(*house_number));
            let house = scores
                .setup
                .context
                .references
                .houses
                .iter()
                .find(|h| h.number == *house_number)
                .unwrap();
            assert_eq!(house.modality_code.as_ref(), Some(modality));
        }
        GeometricDignitySource::AngleProximity {
            angle_code,
            angle_longitude_deg,
            object_longitude_deg,
            orb_deg,
        } => {
            let angle = chart
                .positions
                .iter()
                .find(|p| p.object_code == *angle_code)
                .unwrap();
            assert!((angle.longitude_deg - angle_longitude_deg).abs() < 1e-10);
            assert!((position.longitude_deg - object_longitude_deg).abs() < 1e-10);
            let distance =
                ((position.longitude_deg - angle.longitude_deg + 180.0).rem_euclid(360.0) - 180.0)
                    .abs();
            assert!((distance - orb_deg).abs() < 1e-10);
        }
        GeometricDignitySource::Motion { state, state_id } => {
            assert_eq!(position.motion_state_id, *state_id);
            let motion = scores
                .setup
                .context
                .references
                .motion_states
                .iter()
                .find(|m| Some(m.id) == *state_id)
                .unwrap();
            assert_eq!(motion.code, *state);
        }
        GeometricDignitySource::Horizon {
            position: horizon,
            altitude_deg,
        } => {
            assert_eq!(position.altitude_deg, *altitude_deg);
            let ref_position = scores
                .setup
                .context
                .references
                .horizon_positions
                .iter()
                .find(|h| Some(h.id) == position.horizon_position_id)
                .unwrap();
            assert_eq!(ref_position.code, *horizon);
        }
        GeometricDignitySource::Sect {
            chart_sect,
            object_affinity,
        } => {
            let sun = chart
                .positions
                .iter()
                .find(|p| p.object_code == "sun")
                .unwrap();
            assert_eq!(
                chart_sect,
                if sun.altitude_deg.unwrap() > 0.0 {
                    "day"
                } else {
                    "night"
                }
            );
            let affinity = scores
                .affinities
                .iter()
                .find(|a| a.object_code == position.object_code)
                .unwrap();
            assert_eq!(object_affinity, &affinity.sect_affinity_code);
        }
        GeometricDignitySource::Essential { .. } => {
            panic!("essential reference on an accidental condition")
        }
    }
}

#[tokio::test]
async fn every_classical_rule_is_exercised_with_its_profile_weight() {
    let scores = ScoreSetup::new().await;
    let case = matrix().remove(1);
    let mut charts = Vec::new();
    for profile in &scores.setup.profiles {
        charts.push(scores.chart(&case, profile).await);
    }
    assert_eq!(scores.catalog.essential_dignity_rules.len(), 38);
    for reference in &scores.catalog.essential_dignity_rules {
        let sign_index = scores
            .setup
            .context
            .references
            .signs
            .iter()
            .position(|s| s.code == reference.sign_code)
            .unwrap();
        for (profile, chart) in scores.setup.profiles.iter().zip(&charts) {
            let mut synthetic = chart.clone();
            let position = synthetic
                .positions
                .iter_mut()
                .find(|p| p.object_code == reference.object_code)
                .unwrap();
            relocate(
                position,
                sign_index as f64 * 30.0 + 15.0,
                &scores.setup,
                &synthetic.house_cusps,
            );
            let object_id = position.chart_object_id;
            super::support::refresh_aspects(&mut synthetic, &scores.setup, profile);
            let evidence = scores.evidence(&synthetic, profile).unwrap();
            let dignity = evidence
                .essential_dignities
                .iter()
                .find(|d| d.object_id == object_id)
                .unwrap();
            let rule = dignity
                .rules
                .iter()
                .find(|r| r.code == reference.dignity_type)
                .unwrap();
            let weight = profile
                .profile
                .score_parameters
                .essential_weights
                .iter()
                .find(|w| w.essential_type_code.as_deref() == Some(reference.dignity_type.as_str()))
                .unwrap();
            assert_eq!(
                rule.weight.as_ref().unwrap().score_value,
                weight.score_value
            );
            assert!(
                matches!(rule.source, GeometricDignitySource::Essential { sign_id } if sign_id == scores.setup.context.references.signs[sign_index].id)
            );
        }
    }
}
