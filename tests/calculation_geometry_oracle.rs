use super::support::Setup;
use astral_calculator::astrology::aspects::ProfiledAspectMatch;
use astral_calculator::domain::{
    CalculatedChartFacts, CalculationProfileSnapshot, ObjectPositionFact,
};
use chrono::{DateTime, Duration, Utc};
use std::collections::BTreeMap;

pub struct Samples {
    offsets: BTreeMap<i64, BTreeMap<i32, f64>>,
}

impl Samples {
    pub fn new(setup: &Setup, instant: DateTime<Utc>) -> Self {
        let objects: Vec<_> = setup
            .context
            .chart_objects
            .iter()
            .filter_map(|o| o.swe_id.map(|swe| (o.id, swe)))
            .collect();
        let bodies: Vec<_> = objects.iter().map(|(_, swe)| *swe).collect();
        let mut offsets = BTreeMap::new();
        for seconds in [-60, -1, 1, 60] {
            let samples = setup
                .engine
                .geocentric_samples(instant + Duration::seconds(seconds), &bodies)
                .unwrap();
            let positions = objects
                .iter()
                .map(|(id, swe)| {
                    let sample = samples.positions.iter().find(|p| p.body == *swe).unwrap();
                    (*id, sample.longitude)
                })
                .collect();
            offsets.insert(seconds, positions);
        }
        Self { offsets }
    }

    fn phase(
        &self,
        a: &ObjectPositionFact,
        b: &ObjectPositionFact,
        angle: f64,
        threshold: f64,
        fixed_target: bool,
    ) -> (f64, &'static str, Option<bool>) {
        let orb = distance(a.longitude_deg, b.longitude_deg, angle);
        if orb <= threshold {
            return (orb, "exact", None);
        }
        if a.apparent_speed_deg_per_day.is_none()
            || (!fixed_target && b.apparent_speed_deg_per_day.is_none())
        {
            return (orb, "indeterminate", None);
        }
        let at = |seconds: i64| {
            let positions = &self.offsets[&seconds];
            let source = positions[&a.chart_object_id];
            let target = if fixed_target {
                b.longitude_deg
            } else {
                positions[&b.chart_object_id]
            };
            distance(source, target, angle)
        };
        for step in [60, 1] {
            let before = at(-step);
            let after = at(step);
            let epsilon = 1e-11;
            if orb >= before.min(after) - epsilon
                && orb <= before.max(after) + epsilon
                && (after - before).abs() > epsilon
            {
                return if after < before {
                    (orb, "applying", Some(true))
                } else {
                    (orb, "separating", Some(false))
                };
            }
        }
        panic!(
            "Unresolved finite difference for {} / {} at {angle}",
            a.object_code, b.object_code
        );
    }

    pub fn check_matches(
        &self,
        matches: &[ProfiledAspectMatch],
        left: &[ObjectPositionFact],
        right: &[ObjectPositionFact],
        profile: &CalculationProfileSnapshot,
        fixed: bool,
    ) {
        for m in matches {
            let a = left
                .iter()
                .find(|p| p.chart_object_id == m.source_id)
                .unwrap();
            let b = right
                .iter()
                .find(|p| p.chart_object_id == m.target_id)
                .unwrap();
            let aspect = profile
                .aspects
                .iter()
                .find(|x| x.aspect_id == m.aspect_id)
                .unwrap();
            let (orb, phase, applying) =
                self.phase(a, b, aspect.angle, profile.profile.phase_exact_deg, fixed);
            assert!((m.measurement.orb_deg - orb).abs() < 1e-10);
            assert_eq!(
                m.measurement.phase.code(),
                phase,
                "{} / {} {}",
                a.object_code,
                b.object_code,
                aspect.code
            );
            assert_eq!(m.measurement.is_applying(), applying);
        }
    }

    pub fn check_chart(&self, chart: &CalculatedChartFacts, profile: &CalculationProfileSnapshot) {
        for m in &chart.aspects {
            let a = chart
                .positions
                .iter()
                .find(|p| p.chart_object_id == m.source_chart_object_id)
                .unwrap();
            let b = chart
                .positions
                .iter()
                .find(|p| p.chart_object_id == m.target_chart_object_id)
                .unwrap();
            let aspect = profile
                .aspects
                .iter()
                .find(|x| x.aspect_id == m.aspect_id)
                .unwrap();
            let (orb, phase, applying) =
                self.phase(a, b, aspect.angle, profile.profile.phase_exact_deg, false);
            // Chart facts publish the orb rounded to four decimal places.
            assert!((m.orb_deg - orb).abs() <= 0.000050001);
            assert_eq!(
                m.phase_state, phase,
                "{} / {} {}",
                a.object_code, b.object_code, aspect.code
            );
            assert_eq!(m.is_applying, applying);
        }
    }
}

fn distance(a: f64, b: f64, angle: f64) -> f64 {
    let separation = ((a - b + 180.0).rem_euclid(360.0) - 180.0).abs();
    (separation - angle).abs()
}
