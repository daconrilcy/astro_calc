//! Module astral_calculator\src\features\natal\payload\validate\rulership.rs du moteur astral_calculator.

use crate::domain::BasicRulershipContext;
use crate::domain::DomicileRulerReference;

pub(super) fn has_current_rulership_context(payload: &crate::domain::BasicPayload) -> bool {
    use crate::features::natal::payload::rules::rulership as rules;
    rulership_covers_positions(payload)
        && rules::has_current_rulership_context(&payload.rulership_context)
}

pub(super) fn matches_domicile_ruler_references(
    context: &BasicRulershipContext,
    domicile_rulers: &[DomicileRulerReference],
) -> bool {
    crate::features::natal::payload::rules::rulership::matches_domicile_ruler_references(
        context,
        domicile_rulers,
    )
}

/// Vérifie que les sources des chaînes et des liens couvrent exactement les corps.
fn rulership_covers_positions(payload: &crate::domain::BasicPayload) -> bool {
    let context = &payload.rulership_context;
    let angles: std::collections::HashSet<_> = payload
        .angles
        .iter()
        .map(|a| a.angle_code.as_str())
        .collect();
    let bodies: std::collections::HashMap<_, _> = payload
        .positions
        .iter()
        .filter(|p| !angles.contains(p.object_code.as_str()))
        .map(|p| (p.object_code.as_str(), p.sign_code.as_str()))
        .collect();
    let body_count = payload
        .positions
        .iter()
        .filter(|p| !angles.contains(p.object_code.as_str()))
        .count();
    let sources: std::collections::HashSet<_> = context
        .rulership_chains
        .iter()
        .map(|c| c.object_code.as_str())
        .collect();
    let links: std::collections::HashSet<_> = context
        .dispositor_links
        .iter()
        .map(|l| l.object_code.as_str())
        .collect();
    bodies.len() == body_count
        && sources.len() == context.rulership_chains.len()
        && links.len() == context.dispositor_links.len()
        && sources.len() == bodies.len()
        && links.len() == bodies.len()
        && bodies
            .keys()
            .all(|body| sources.contains(body) && links.contains(body))
        && context.dispositor_links.iter().all(|link| {
            bodies.get(link.object_code.as_str()) == Some(&link.object_sign_code.as_str())
                && bodies.contains_key(link.dispositor_object_code.as_str())
        })
}
