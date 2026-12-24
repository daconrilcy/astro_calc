use super::{
    series::{MeasureRun, StateRun},
    WindowAccumulator, WindowError,
};
use crate::astrology::rulership::{house_rulers, rulership_graph};
use crate::domain::{
    CalculatedChartFacts, CalculationProfileSnapshot, GeometricEvidence, ObjectPositionFact,
};
use serde_json::{json, Value};

struct Sample {
    second: i64,
    data: WindowAccumulator,
}

impl Sample {
    fn state(&mut self, key: String, state: Value) -> Result<(), WindowError> {
        let run = StateRun {
            first: self.second,
            last: self.second,
            state,
        };
        if self.data.states.insert(key, vec![run]).is_some() {
            return Err(WindowError::InvalidFacts);
        }
        Ok(())
    }

    fn measure(
        &mut self,
        key: String,
        value: Option<f64>,
        circular: bool,
    ) -> Result<(), WindowError> {
        if let Some(value) = value {
            if !value.is_finite() {
                return Err(WindowError::InvalidFacts);
            }
            let run = MeasureRun::single(self.second, value, circular);
            if self.data.measures.insert(key, vec![run]).is_some() {
                return Err(WindowError::InvalidFacts);
            }
        }
        Ok(())
    }

    fn position(
        &mut self,
        p: &ObjectPositionFact,
        local: bool,
        angle: bool,
    ) -> Result<(), WindowError> {
        let key = format!("position/{}", p.chart_object_id);
        let context = p.context();
        let motion = context.as_ref().and_then(|c| c.motion_context.as_ref());
        let visibility = context.as_ref().and_then(|c| c.visibility_context.as_ref());
        self.state(key.clone(), json!({
            "object_id": p.chart_object_id, "sign_id": p.sign_id,
            "house": if local { p.house_number } else { None },
            "motion_id": p.motion_state_id,
            "horizon_id": if local { p.horizon_position_id } else { None },
            "motion": motion.and_then(|m| m.motion_state.as_ref()),
            "horizon": if local { visibility.and_then(|v| v.horizon_position.as_ref()) } else { None },
            "angle": angle,
            "unknowns": {
                "speed": p.apparent_speed_deg_per_day.is_none().then_some("source_unavailable"),
                "latitude": p.latitude_deg.is_none().then_some("source_unavailable"),
                "local": (!local).then_some("location_unavailable"),
                "altitude": (local && p.altitude_deg.is_none()).then_some("source_unavailable")
            }
        }))?;
        self.measure(format!("{key}/longitude"), Some(p.longitude_deg), true)?;
        let within_sign = p.longitude_deg.rem_euclid(30.0);
        self.measure(
            format!("{key}/sign_boundary_distance"),
            Some(within_sign.min(30.0 - within_sign)),
            false,
        )?;
        self.measure(format!("{key}/latitude"), p.latitude_deg, false)?;
        self.measure(format!("{key}/speed"), p.apparent_speed_deg_per_day, false)?;
        if local {
            self.measure(format!("{key}/altitude"), p.altitude_deg, false)?;
        }
        Ok(())
    }

    fn aspect(&mut self, a: &crate::domain::AspectFact) -> Result<(), WindowError> {
        let key = format!(
            "aspect/{}/{}/{}",
            a.source_chart_object_id, a.target_chart_object_id, a.aspect_id
        );
        let note = a.calculation_notes_json.as_ref();
        self.state(
            key.clone(),
            json!({
                "aspect_id": a.aspect_id, "phase": a.phase_state, "applying": a.is_applying,
                "exact": a.is_exact,
                "strength_available": a.strength_score.is_some(),
                "rule": note.and_then(|n| n.get("selected_rule_id")),
                "fallback": note.and_then(|n| n.get("fallback_definition_id")),
                "reason": note.and_then(|n| n.get("orb_reason")),
                "exact_angle_deg": note.and_then(|n| n.get("exact_angle_deg")),
                "reference_version_id": note.and_then(|n| n.get("reference_version_id")),
                "orb_limit_deg": note.and_then(|n| n.get("orb_limit_deg"))
            }),
        )?;
        self.measure(format!("{key}/orb"), Some(a.orb_deg), false)?;
        self.measure(format!("{key}/strength"), a.strength_score, false)
    }

    fn geometry(&mut self, g: &GeometricEvidence) -> Result<(), WindowError> {
        self.state(
            "lunar_phase".into(),
            json!({
                "code": g.lunar_phase.phase_code, "family": g.lunar_phase.cycle_family,
                "major": g.lunar_phase.is_major_lunar_phase
            }),
        )?;
        self.measure(
            "lunar_phase/angle".into(),
            Some(g.lunar_phase.sun_moon_angle_deg),
            true,
        )?;
        self.measure(
            "lunar_phase/distance_to_exact".into(),
            Some(g.lunar_phase.distance_to_exact_phase_deg),
            false,
        )?;
        for score in &g.house_scores {
            let key = format!("house_score/{}", score.house_number);
            self.measure(format!("{key}/total"), Some(score.total), false)?;
            for term in &score.terms {
                let term_key = format!("{key}/{}/{}", term.object_id, term.factor_code);
                self.state(
                    term_key.clone(),
                    json!({"factor": term.factor_code, "references": term.references}),
                )?;
                self.measure(
                    format!("{term_key}/contribution"),
                    Some(term.contribution),
                    false,
                )?;
                self.measure(format!("{term_key}/weight"), Some(term.weight), false)?;
                self.measure(format!("{term_key}/value"), Some(term.value), false)?;
            }
        }
        self.dignities("essential", &g.essential_dignities)?;
        self.dignities("accidental", &g.accidental_dignities)
    }

    fn dignities(
        &mut self,
        kind: &str,
        values: &[crate::domain::GeometricDignity],
    ) -> Result<(), WindowError> {
        for d in values {
            let key = format!("{kind}/{}", d.object_id);
            self.state(key.clone(), json!({"applicable": d.applicable}))?;
            if let Some(score) = &d.score {
                self.measure(format!("{key}/score"), Some(score.total), false)?;
                self.measure(format!("{key}/delta"), Some(score.delta_sum), false)?;
            }
            for rule in &d.rules {
                let rule_key = format!("{key}/{}", rule.code);
                let mut source =
                    serde_json::to_value(&rule.source).map_err(|_| WindowError::InvalidFacts)?;
                if let Some(proximity) = source
                    .get_mut("AngleProximity")
                    .and_then(Value::as_object_mut)
                {
                    for field in ["angle_longitude_deg", "object_longitude_deg", "orb_deg"] {
                        let value = proximity.remove(field).and_then(|v| v.as_f64());
                        self.measure(
                            format!("{rule_key}/{field}"),
                            value,
                            field.contains("longitude"),
                        )?;
                    }
                }
                if let Some(horizon) = source.get_mut("Horizon").and_then(Value::as_object_mut) {
                    let altitude = horizon.remove("altitude_deg").and_then(|v| v.as_f64());
                    self.measure(format!("{rule_key}/altitude"), altitude, false)?;
                }
                self.state(
                    rule_key.clone(),
                    json!({"source": source, "weight": rule.weight}),
                )?;
                self.measure(format!("{rule_key}/strength"), Some(rule.strength), false)?;
                self.measure(format!("{rule_key}/delta"), rule.score_delta, false)?;
            }
        }
        Ok(())
    }
}

fn validate_facts(
    facts: &CalculatedChartFacts,
    profile: &CalculationProfileSnapshot,
    geometry: Option<&GeometricEvidence>,
) -> Result<bool, WindowError> {
    let local = !facts.house_cusps.is_empty();
    if facts.positions.is_empty()
        || (local && geometry.is_none())
        || geometry.is_some_and(|g| {
            g.profile_code != profile.profile.code || g.reference_version != profile.version
        })
        || (!local
            && geometry
                .is_some_and(|g| !g.house_scores.is_empty() || !g.accidental_dignities.is_empty()))
    {
        return Err(WindowError::InvalidFacts);
    }
    let ids: std::collections::BTreeSet<_> =
        facts.positions.iter().map(|p| p.chart_object_id).collect();
    if ids.len() != facts.positions.len()
        || facts.aspects.iter().any(|a| {
            a.source_chart_object_id == a.target_chart_object_id
                || !ids.contains(&a.source_chart_object_id)
                || !ids.contains(&a.target_chart_object_id)
        })
    {
        return Err(WindowError::InvalidFacts);
    }
    let angle_ids: std::collections::BTreeSet<_> =
        profile.angle_objects.values().copied().collect();
    let expected: std::collections::BTreeSet<_> = profile
        .profile
        .body_types
        .keys()
        .filter(|id| local || !angle_ids.contains(id))
        .copied()
        .collect();
    let actual: std::collections::BTreeSet<_> = ids
        .iter()
        .filter(|id| local || !angle_ids.contains(id))
        .copied()
        .collect();
    if expected != actual {
        return Err(WindowError::InvalidFacts);
    }
    Ok(local)
}

fn local_facts(
    sample: &mut Sample,
    facts: &CalculatedChartFacts,
    profile: &CalculationProfileSnapshot,
) -> Result<(), WindowError> {
    let is_angle = |id| profile.angle_objects.values().any(|v| *v == id);
    for position in &facts.positions {
        for angle in facts.positions.iter().filter(|p| {
            is_angle(p.chart_object_id) && p.chart_object_id != position.chart_object_id
        }) {
            let delta = (position.longitude_deg - angle.longitude_deg).rem_euclid(360.0);
            sample.measure(
                format!(
                    "angle_distance/{}/{}",
                    position.chart_object_id, angle.chart_object_id
                ),
                Some(delta.min(360.0 - delta)),
                false,
            )?;
        }
    }
    let rulers =
        house_rulers(&facts.house_cusps, profile).map_err(|_| WindowError::InvalidFacts)?;
    for ruler in rulers {
        sample.state(
            format!("house_ruler/{}", ruler.house_number),
            json!({
                "sign_id": ruler.sign_id, "object_id": ruler.object_id, "weight": ruler.weight
            }),
        )?;
    }
    for cusp in &facts.house_cusps {
        let key = format!("cusp/{}", cusp.house_number);
        sample.state(
            key.clone(),
            json!({"house_id": cusp.house_id, "sign_id": cusp.sign_id}),
        )?;
        sample.measure(format!("{key}/longitude"), Some(cusp.longitude_deg), true)?;
        let within_sign = cusp.longitude_deg.rem_euclid(30.0);
        sample.measure(
            format!("{key}/sign_boundary_distance"),
            Some(within_sign.min(30.0 - within_sign)),
            false,
        )?;
    }

    Ok(())
}

pub(super) fn sample(
    second: i64,
    facts: &CalculatedChartFacts,
    profile: &CalculationProfileSnapshot,
    geometry: Option<&GeometricEvidence>,
) -> Result<WindowAccumulator, WindowError> {
    let local = validate_facts(facts, profile, geometry)?;
    let chains =
        rulership_graph(&facts.positions, profile).map_err(|_| WindowError::InvalidFacts)?;
    let mut sample = Sample {
        second,
        data: WindowAccumulator {
            profile: Some((profile.profile.code.clone(), profile.version.clone())),
            first: Some(second),
            last: Some(second),
            seconds: 1,
            spans: vec![(second, second)],
            local: Some(local),
            positions: facts
                .positions
                .iter()
                .filter(|p| {
                    local
                        || !profile
                            .angle_objects
                            .values()
                            .any(|id| *id == p.chart_object_id)
                })
                .map(|p| p.chart_object_id)
                .collect(),
            ..WindowAccumulator::default()
        },
    };
    let is_angle = |id| profile.angle_objects.values().any(|v| *v == id);
    for p in &facts.positions {
        let angle = is_angle(p.chart_object_id);
        if !angle || local {
            sample.position(p, local, angle)?;
        }
    }
    if local {
        local_facts(&mut sample, facts, profile)?;
    }
    for a in &facts.aspects {
        if local || (!is_angle(a.source_chart_object_id) && !is_angle(a.target_chart_object_id)) {
            sample.aspect(a)?;
        }
    }
    for chain in &chains {
        sample.state(
            format!("chain/{}", chain.source_object_id),
            serde_json::to_value(chain).map_err(|_| WindowError::InvalidFacts)?,
        )?;
    }
    if let Some(g) = geometry {
        let sun = facts
            .positions
            .iter()
            .find(|p| p.object_code == g.lunar_phase.sun_object_code);
        let horizon = sun
            .and_then(|p| p.visibility_context())
            .and_then(|v| v.horizon_position);
        let sect = if local {
            match horizon.as_deref() {
                Some("above_horizon") => Some("day"),
                Some("below_horizon") => Some("night"),
                Some("on_horizon") => Some("all"),
                _ => None,
            }
        } else {
            None
        };
        sample.state("sect".into(), json!({"sect": sect, "reason": if !local { Some("location_unavailable") } else if sect.is_none() { Some("sun_horizon_unavailable") } else { None }}))?;
        sample.geometry(g)?;
    } else {
        sample.state(
            "lunar_phase".into(),
            json!({"unknown": "phase_reference_unavailable"}),
        )?;
        sample.state(
            "sect".into(),
            json!({"sect": null, "reason": "location_unavailable"}),
        )?;
    }
    Ok(sample.data)
}
