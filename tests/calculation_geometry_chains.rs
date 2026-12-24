use super::support::{matrix, relocate, Setup};
use astral_calculator::astrology::rulership::{rulership_graph, RulershipTermination};
use astral_calculator::domain::{CalculationProfileSnapshot, ObjectPositionFact};
use std::collections::{BTreeMap, BTreeSet};

fn arrange(
    positions: &mut [ObjectPositionFact],
    profile: &CalculationProfileSnapshot,
    edges: &BTreeMap<i32, i32>,
    setup: &Setup,
    cusps: &[astral_calculator::domain::HouseCuspFact],
) {
    for position in positions {
        let Some(next) = edges.get(&position.chart_object_id) else {
            continue;
        };
        let domicile = profile
            .domiciles
            .iter()
            .find(|r| r.chart_object_id == *next)
            .unwrap();
        let slot = profile
            .signs
            .iter()
            .position(|s| s.id == domicile.sign_id)
            .unwrap();
        relocate(position, slot as f64 * 30.0 + 15.0, setup, cusps);
    }
}

#[tokio::test]
async fn chains_follow_every_edge_and_terminate_at_the_first_repeat() {
    let setup = Setup::new().await;
    let case = matrix().remove(1);
    let chart = setup.chart(&setup.input(&case).await);
    for profile in &setup.profiles {
        let chains = rulership_graph(&chart.positions, profile).unwrap();
        assert_eq!(chains.len(), 10);
        for chain in &chains {
            let mut seen = BTreeMap::new();
            let mut current = chain.source_object_id;
            for (index, step) in chain.steps.iter().enumerate() {
                assert!(seen.insert(current, index).is_none());
                let position = chart
                    .positions
                    .iter()
                    .find(|p| p.chart_object_id == current)
                    .unwrap();
                let ruler = profile
                    .domiciles
                    .iter()
                    .find(|r| r.sign_id == position.sign_id)
                    .unwrap();
                assert_eq!(
                    (step.object_id, step.sign_id, step.ruler_object_id),
                    (current, position.sign_id, ruler.chart_object_id)
                );
                assert_eq!(step.weight, ruler.weight);
                current = step.ruler_object_id;
            }
            let index = seen[&current];
            let expected = match chain.steps.len() - index {
                1 => RulershipTermination::SelfRulership { index },
                2 => RulershipTermination::MutualReception { index },
                _ => RulershipTermination::Cycle { index },
            };
            assert_eq!(chain.termination, expected);
        }
        let rulers: Vec<_> = profile
            .domiciles
            .iter()
            .map(|d| d.chart_object_id)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        assert!(rulers.len() >= 7);
        for length in [1, 2, 3, 7] {
            let edges: BTreeMap<_, _> = (0..length)
                .map(|i| (rulers[i], rulers[(i + 1) % length]))
                .collect();
            let mut positions = chart.positions.clone();
            arrange(&mut positions, profile, &edges, &setup, &chart.house_cusps);
            let graph = rulership_graph(&positions, profile).unwrap();
            let chain = graph
                .iter()
                .find(|c| c.source_object_id == rulers[0])
                .unwrap();
            assert_eq!(chain.steps.len(), length);
            let termination = match length {
                1 => RulershipTermination::SelfRulership { index: 0 },
                2 => RulershipTermination::MutualReception { index: 0 },
                _ => RulershipTermination::Cycle { index: 0 },
            };
            assert_eq!(chain.termination, termination);
        }
        let mut missing = chart.positions.clone();
        let ruler = profile
            .domiciles
            .iter()
            .find(|d| d.chart_object_id == rulers[0])
            .unwrap();
        missing.retain(|p| p.chart_object_id != ruler.chart_object_id);
        assert!(rulership_graph(&missing, profile).is_err());
        let mut invalid = profile.clone();
        invalid.domiciles.pop();
        assert!(rulership_graph(&chart.positions, &invalid).is_err());
    }
}
