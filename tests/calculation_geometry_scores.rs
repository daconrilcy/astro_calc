use super::support::{matrix, Setup};
use astral_calculator::astrology::ephemeris::EphemerisEngine;
use astral_calculator::astrology::profile::ProfileContext;
use astral_calculator::domain::{
    AccidentalDignityConditionReference, BasicPayloadCatalog, CalculatedChartFacts,
    CalculationProfileSnapshot, GeometricEvidence, LunarPhaseReference,
    ObjectSectAffinityReference,
};
use astral_calculator::features::natal::payload::build::build_geometric_evidence;
use astral_calculator::infra::db::catalog_repository::CatalogRepository;
use std::collections::BTreeSet;

pub(super) struct ScoreSetup {
    pub setup: Setup,
    pub catalog: BasicPayloadCatalog,
    pub conditions: Vec<AccidentalDignityConditionReference>,
    pub affinities: Vec<ObjectSectAffinityReference>,
    pub lunar: Vec<LunarPhaseReference>,
}

impl ScoreSetup {
    pub async fn new() -> Self {
        let setup = Setup::new().await;
        let catalog = CatalogRepository::new(setup.repo.pool().clone())
            .basic_payload_catalog(
                "basic",
                "natal_structured_v14",
                setup.context.reference_version_id,
            )
            .await
            .unwrap();
        let conditions = setup
            .repo
            .accidental_dignity_condition_references()
            .await
            .unwrap();
        let affinities = setup.repo.object_sect_affinity_references().await.unwrap();
        let lunar = setup.repo.lunar_phase_references().await.unwrap();
        Self {
            setup,
            catalog,
            conditions,
            affinities,
            lunar,
        }
    }

    pub fn evidence(
        &self,
        chart: &CalculatedChartFacts,
        profile: &CalculationProfileSnapshot,
    ) -> Result<GeometricEvidence, astral_calculator::runtime::RuntimeError> {
        build_geometric_evidence(
            chart,
            profile,
            &self.catalog,
            &self.conditions,
            &self.affinities,
            &self.lunar,
        )
    }

    pub async fn chart(
        &self,
        case: &super::support::Case,
        profile: &CalculationProfileSnapshot,
    ) -> CalculatedChartFacts {
        let input = self.setup.input(case).await;
        self.setup
            .engine
            .calculate_profile_chart(
                &input,
                &self.setup.context.chart_objects,
                &self.setup.context.aspect_definitions,
                Some(&self.setup.context.house_system),
                &self.setup.context.references,
                profile,
                ProfileContext::Natal,
            )
            .unwrap()
    }
}

#[tokio::test]
async fn every_house_score_has_unique_typed_recomposable_terms() {
    let scores = ScoreSetup::new().await;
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
            for profile in &scores.setup.profiles {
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
                assert_eq!(evidence.profile_code, profile.profile.code);
                assert_eq!(evidence.house_scores.len(), 12);
                let mut houses = BTreeSet::new();
                let mut angle_terms = BTreeSet::new();
                for score in &evidence.house_scores {
                    assert!(houses.insert(score.house_number));
                    let mut keys = BTreeSet::new();
                    let mut sum = 0.0;
                    for term in &score.terms {
                        let expected = independent_value(
                            &scores,
                            &chart,
                            profile,
                            &evidence,
                            term.object_id,
                            &term.factor_code,
                        );
                        assert!(
                            (term.value - expected).abs() < 1e-10,
                            "{} {}",
                            term.object_id,
                            term.factor_code
                        );
                        assert!(
                            keys.insert((term.object_id, term.factor_code.as_str())),
                            "duplicate term"
                        );
                        if chart.positions.iter().any(|p| {
                            p.chart_object_id == term.object_id
                                && p.apparent_speed_deg_per_day.is_none()
                        }) {
                            assert!(
                                angle_terms.insert((term.object_id, term.factor_code.as_str())),
                                "angle counted twice"
                            );
                        }
                        let weight = profile
                            .profile
                            .score_parameters
                            .dominance_weights
                            .iter()
                            .find(|w| w.factor_code == term.factor_code)
                            .unwrap();
                        assert_eq!(term.weight, weight.weight);
                        assert!((term.contribution - term.value * term.weight).abs() < 1e-10);
                        assert!(!term.references.is_empty());
                        for reference in &term.references {
                            assert!(
                                reference_resolves(reference, &chart, profile, &evidence),
                                "{reference:?}"
                            );
                        }
                        sum += term.contribution;
                    }
                    assert!((score.total - sum).abs() < 1e-10);
                }
            }
        }
    }
}

fn independent_value(
    scores: &ScoreSetup,
    chart: &CalculatedChartFacts,
    profile: &CalculationProfileSnapshot,
    evidence: &GeometricEvidence,
    id: i32,
    factor: &str,
) -> f64 {
    let position = chart
        .positions
        .iter()
        .find(|p| p.chart_object_id == id)
        .unwrap();
    let ruler = |house| {
        let cusp = chart
            .house_cusps
            .iter()
            .find(|c| c.house_number == house)
            .unwrap();
        profile
            .domiciles
            .iter()
            .find(|d| d.sign_id == cusp.sign_id)
            .unwrap()
            .chart_object_id
    };
    match factor {
        "chart_ruler" => f64::from(id == ruler(1)),
        "angularity" => {
            let house = scores
                .setup
                .context
                .references
                .houses
                .iter()
                .find(|h| Some(h.number) == position.house_number)
                .unwrap();
            let limit = profile
                .profile
                .score_parameters
                .accidental_parameters
                .angle_proximity_max_orb_deg;
            let near_angle = chart.positions.iter().any(|angle| {
                if angle.chart_object_id == id
                    || !profile
                        .angle_objects
                        .values()
                        .any(|a| *a == angle.chart_object_id)
                {
                    return false;
                }
                let delta = (position.longitude_deg - angle.longitude_deg).rem_euclid(360.0);
                delta.min(360.0 - delta) <= limit
            });
            f64::from(house.modality_code.as_deref() == Some("angular") || near_angle)
        }
        "condition_strength" => {
            let score = evidence
                .accidental_dignities
                .iter()
                .find(|d| d.object_id == id)
                .unwrap()
                .score
                .as_ref()
                .unwrap();
            (score.total - score.minimum) / (score.maximum - score.minimum)
        }
        "visibility" => f64::from(position.altitude_deg.unwrap() >= 0.0),
        "most_elevated" => {
            let highest = chart
                .positions
                .iter()
                .filter_map(|p| p.altitude_deg)
                .max_by(f64::total_cmp)
                .unwrap();
            f64::from(position.altitude_deg == Some(highest))
        }
        "luminary_emphasis" => {
            let object = scores
                .setup
                .context
                .chart_objects
                .iter()
                .find(|o| o.id == id)
                .unwrap();
            f64::from(object.is_luminary.unwrap_or(false))
        }
        "house_rulership_load" => {
            (1..=12).filter(|&house| ruler(house) == id).count() as f64 / 12.0
        }
        "aspect_centrality" => {
            let peers: BTreeSet<_> = chart
                .aspects
                .iter()
                .filter_map(|a| {
                    if a.source_chart_object_id == id {
                        Some(a.target_chart_object_id)
                    } else if a.target_chart_object_id == id {
                        Some(a.source_chart_object_id)
                    } else {
                        None
                    }
                })
                .collect();
            peers.len() as f64 / (chart.positions.len() - 1) as f64
        }
        _ => panic!("unknown factor {factor}"),
    }
}

fn reference_resolves(
    reference: &astral_calculator::domain::GeometricFactRef,
    chart: &CalculatedChartFacts,
    profile: &CalculationProfileSnapshot,
    evidence: &GeometricEvidence,
) -> bool {
    use astral_calculator::domain::GeometricFactRef::*;
    match reference {
        Position(id) => chart.positions.iter().any(|p| p.chart_object_id == *id),
        HouseCusp(n) => chart.house_cusps.iter().any(|c| c.house_number == *n),
        Aspect(a, b, id) => chart.aspects.iter().any(|x| {
            x.source_chart_object_id == *a && x.target_chart_object_id == *b && x.aspect_id == *id
        }),
        Domicile(sign) => profile.domiciles.iter().any(|d| d.sign_id == *sign),
        EssentialDignity(id, code) => evidence
            .essential_dignities
            .iter()
            .any(|d| d.object_id == *id && d.rules.iter().any(|r| r.code == *code)),
        AccidentalDignity(id, code) => evidence
            .accidental_dignities
            .iter()
            .any(|d| d.object_id == *id && d.rules.iter().any(|r| r.code == *code)),
    }
}

#[tokio::test]
async fn changed_and_missing_weights_affect_only_their_own_terms() {
    let scores = ScoreSetup::new().await;
    let case = matrix().remove(1);
    for profile in &scores.setup.profiles {
        let chart = scores.chart(&case, profile).await;
        let before = scores.evidence(&chart, profile).unwrap();
        let factor = before
            .house_scores
            .iter()
            .flat_map(|h| &h.terms)
            .find(|t| t.value != 0.0)
            .unwrap()
            .factor_code
            .clone();
        let mut changed = profile.clone();
        let weight = changed
            .profile
            .score_parameters
            .dominance_weights
            .iter_mut()
            .find(|w| w.factor_code == factor)
            .unwrap();
        weight.weight += 0.125;
        let after = scores.evidence(&chart, &changed).unwrap();
        for house in &before.house_scores {
            let updated = after
                .house_scores
                .iter()
                .find(|h| h.house_number == house.house_number)
                .unwrap();
            let mut delta = 0.0;
            for term in &house.terms {
                let new = updated
                    .terms
                    .iter()
                    .find(|t| t.object_id == term.object_id && t.factor_code == term.factor_code)
                    .unwrap();
                assert_eq!(new.value, term.value);
                let expected = if term.factor_code == factor {
                    term.value * 0.125
                } else {
                    0.0
                };
                assert!((new.contribution - term.contribution - expected).abs() < 1e-10);
                delta += expected;
            }
            assert!((updated.total - house.total - delta).abs() < 1e-10);
        }
        changed
            .profile
            .score_parameters
            .dominance_weights
            .retain(|w| w.factor_code != factor);
        assert!(scores.evidence(&chart, &changed).is_err());
        let mut missing = profile.clone();
        let code = before
            .essential_dignities
            .iter()
            .flat_map(|d| &d.rules)
            .next()
            .unwrap()
            .code
            .clone();
        missing
            .profile
            .score_parameters
            .essential_weights
            .retain(|w| w.essential_type_code.as_deref() != Some(&code));
        assert!(scores.evidence(&chart, &missing).is_err());
    }
}

#[tokio::test]
async fn calculated_profile_identity_cannot_be_crossed_even_without_aspects() {
    let scores = ScoreSetup::new().await;
    let input = scores.setup.input(&matrix().remove(1)).await;
    let profiles = &scores.setup.profiles;
    for definitions in [&scores.setup.context.aspect_definitions[..], &[][..]] {
        let selections: Vec<_> = profiles
            .iter()
            .map(|profile| {
                let mut selected = profile.clone();
                if definitions.is_empty() {
                    selected.aspects.clear();
                    selected.rules.clear();
                }
                selected
            })
            .collect();
        let charts: Vec<_> = selections
            .iter()
            .map(|selected| {
                scores
                    .setup
                    .engine
                    .calculate_profile_chart(
                        &input,
                        &scores.setup.context.chart_objects,
                        definitions,
                        Some(&scores.setup.context.house_system),
                        &scores.setup.context.references,
                        selected,
                        ProfileContext::Natal,
                    )
                    .unwrap()
            })
            .collect();
        for (i, chart) in charts.iter().enumerate() {
            assert!(scores.evidence(chart, &selections[i]).is_ok());
            assert!(scores.evidence(chart, &selections[1 - i]).is_err());
            if definitions.is_empty() {
                assert!(chart.aspects.is_empty());
            }
        }
    }
}

#[tokio::test]
async fn angularity_is_one_term_for_house_or_proximity() {
    let scores = ScoreSetup::new().await;
    let profile = &scores.setup.profiles[0];
    let chart = scores.chart(&matrix().remove(1), profile).await;
    let mut cases = BTreeSet::new();
    for limit in [0.0, 180.0] {
        let mut selected = profile.clone();
        selected
            .profile
            .score_parameters
            .accidental_parameters
            .angle_proximity_max_orb_deg = limit;
        let evidence = scores.evidence(&chart, &selected).unwrap();
        for house in &evidence.house_scores {
            for term in house.terms.iter().filter(|t| t.factor_code == "angularity") {
                let position = chart
                    .positions
                    .iter()
                    .find(|p| p.chart_object_id == term.object_id)
                    .unwrap();
                let angular = position
                    .context()
                    .and_then(|c| c.house_modality)
                    .and_then(|m| m.code)
                    .as_deref()
                    == Some("angular");
                let near = term.references.iter().filter(|r| matches!(r, astral_calculator::domain::GeometricFactRef::Position(id) if *id != term.object_id)).count() > 0;
                assert_eq!(term.value, f64::from(angular || near));
                cases.insert((angular, near));
            }
        }
    }
    assert!(cases.contains(&(true, true)));
    assert!(cases.contains(&(false, true)));
    assert!(cases.contains(&(false, false)));
}

#[tokio::test]
async fn published_accidental_inputs_cannot_be_removed_or_changed() {
    let scores = ScoreSetup::new().await;
    let profile = &scores.setup.profiles[0];
    let chart = scores.chart(&matrix().remove(1), profile).await;
    let check = |catalog: &BasicPayloadCatalog,
                 conditions: &[AccidentalDignityConditionReference],
                 affinities: &[ObjectSectAffinityReference]| {
        build_geometric_evidence(
            &chart,
            profile,
            catalog,
            conditions,
            affinities,
            &scores.lunar,
        )
    };
    assert!(check(&scores.catalog, &scores.conditions, &scores.affinities).is_ok());
    let mut catalog = scores.catalog.clone();
    let mut conditions = scores.conditions.clone();
    catalog
        .accidental_triggers
        .retain(|t| t.condition_code != "above_horizon");
    conditions.retain(|c| c.condition_code != "above_horizon");
    assert!(check(&catalog, &conditions, &scores.affinities).is_err());
    let mut conditions = scores.conditions.clone();
    conditions
        .iter_mut()
        .find(|c| c.condition_code == "angular_house")
        .unwrap()
        .score_delta += 0.1;
    assert!(check(&scores.catalog, &conditions, &scores.affinities).is_err());
    let mut affinities = scores.affinities.clone();
    affinities.pop();
    assert!(check(&scores.catalog, &scores.conditions, &affinities).is_err());
}
