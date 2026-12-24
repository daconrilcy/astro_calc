//! Module astral_calculator\src\features\natal\payload\build\rulership.rs du moteur astral_calculator.

use crate::astrology::rulership::{
    rulership_graph_for_sources, HouseRuler, RulershipChain, RulershipTermination,
};
use crate::domain::{
    BasicChartEmphasis, BasicRulershipChain, BasicRulershipContext, BasicSignal,
    DomicileRulerReference, ObjectPositionFact, ProfileDomicile,
};
use std::collections::{HashMap, HashSet};

pub(super) fn build_rulership_context(
    positions: &[ObjectPositionFact],
    chart_emphasis: &BasicChartEmphasis,
    rulers: &[DomicileRulerReference],
    house_rulers: &[HouseRuler],
    chains: Option<&[crate::domain::BasicRulershipChain]>,
    signals: &[BasicSignal],
    locale: &str,
) -> BasicRulershipContext {
    let historical;
    let chains = match chains {
        Some(chains) => chains,
        None => {
            historical = historical_chains(positions, rulers);
            &historical
        }
    };
    crate::features::natal::payload::rules::rulership::build_rulership_context(
        positions,
        chart_emphasis,
        rulers,
        house_rulers,
        chains,
        signals,
        locale,
    )
}

pub(super) fn project_rulership_chains(
    chains: &[RulershipChain],
    positions: &[ObjectPositionFact],
) -> Result<Vec<crate::domain::BasicRulershipChain>, crate::shared::error::RuntimeError> {
    project_chains(chains, positions)
}

/// Traduit et contrôle les références du graphe avant sa projection.
fn project_chains(
    chains: &[RulershipChain],
    positions: &[ObjectPositionFact],
) -> Result<Vec<BasicRulershipChain>, crate::shared::error::RuntimeError> {
    let invalid = || {
        crate::shared::error::RuntimeError::InvalidRuntimeTable(
            "invalid projected rulership chain".into(),
        )
    };
    let by_id: HashMap<_, _> = positions.iter().map(|p| (p.chart_object_id, p)).collect();
    if by_id.len() != positions.len() {
        return Err(invalid());
    }
    chains
        .iter()
        .map(|chain| {
            let source = by_id.get(&chain.source_object_id).ok_or_else(invalid)?;
            let mut path = vec![source.object_code.clone()];
            let mut current = chain.source_object_id;
            let mut seen = HashSet::from([current]);
            for (index, step) in chain.steps.iter().enumerate() {
                let position = by_id.get(&current).ok_or_else(invalid)?;
                let target = by_id.get(&step.ruler_object_id).ok_or_else(invalid)?;
                if step.object_id != current
                    || step.sign_id != position.sign_id
                    || !step.weight.is_finite()
                {
                    return Err(invalid());
                }
                if !seen.insert(step.ruler_object_id) && index + 1 != chain.steps.len() {
                    return Err(invalid());
                }
                path.push(target.object_code.clone());
                current = step.ruler_object_id;
            }
            let index = match chain.termination {
                RulershipTermination::SelfRulership { index }
                | RulershipTermination::MutualReception { index }
                | RulershipTermination::Cycle { index } => index,
            };
            let count = chain.steps.len();
            if count == 0 || index >= count || path.get(index) != path.last() {
                return Err(invalid());
            }
            let termination = match (chain.termination, count - index) {
                (RulershipTermination::SelfRulership { .. }, 1) => "final_dispositor",
                (RulershipTermination::MutualReception { .. }, 2) => "mutual_reception",
                (RulershipTermination::Cycle { .. }, 3..) => "cycle",
                _ => return Err(invalid()),
            };
            Ok(BasicRulershipChain {
                object_code: source.object_code.clone(),
                chain: path,
                termination: termination.into(),
            })
        })
        .collect()
}

/// Adapte les références du parcours historique au même calcul de cycles.
fn historical_chains(
    positions: &[ObjectPositionFact],
    rulers: &[DomicileRulerReference],
) -> Vec<BasicRulershipChain> {
    let mut by_sign = HashMap::new();
    for ruler in rulers {
        by_sign.entry(ruler.sign_id).or_insert(ProfileDomicile {
            sign_id: ruler.sign_id,
            chart_object_id: ruler.chart_object_id,
            weight: ruler.weight,
        });
    }
    let domiciles: Vec<_> = by_sign.into_values().collect();
    positions
        .iter()
        .filter(|position| {
            crate::features::natal::payload::rules::rulership::is_mobile_position(position)
        })
        .flat_map(|position| {
            match rulership_graph_for_sources(positions, &domiciles, &[position.chart_object_id])
                .and_then(|chains| project_chains(&chains, positions))
            {
                Ok(chains) => chains,
                Err(_) => vec![BasicRulershipChain {
                    object_code: position.object_code.clone(),
                    chain: vec![position.object_code.clone()],
                    termination: "unresolved".into(),
                }],
            }
        })
        .collect()
}
