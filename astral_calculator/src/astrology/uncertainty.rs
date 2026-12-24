//! Aggregation of facts on the UTC second grid.
mod instant;
mod series;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use crate::domain::{CalculatedChartFacts, CalculationProfileSnapshot, GeometricEvidence};
pub use series::{MeasurePoint, MeasureRun, StateRun};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowError {
    FractionalSecond,
    Unordered,
    InvalidFacts,
    ProfileMismatch,
    Empty,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(try_from = "AccumulatorWire", deny_unknown_fields)]
pub struct WindowAccumulator {
    profile: Option<(String, String)>,
    first: Option<i64>,
    last: Option<i64>,
    seconds: u64,
    spans: Vec<(i64, i64)>,
    local: Option<bool>,
    positions: BTreeSet<i32>,
    states: BTreeMap<String, Vec<StateRun>>,
    measures: BTreeMap<String, Vec<MeasureRun>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowSummary {
    pub profile: (String, String),
    pub first_second: i64,
    pub last_second: i64,
    pub observed_seconds: u64,
    pub states: BTreeMap<String, Vec<StateRun>>,
    pub measures: BTreeMap<String, Vec<MeasureRun>>,
}

impl WindowAccumulator {
    /// Validate restored tracks against the effective profile and the producer's shape.
    pub fn validate_context(
        &self,
        profile: &CalculationProfileSnapshot,
        local: bool,
    ) -> Result<(), WindowError> {
        if self.seconds == 0 {
            return Ok(());
        }
        let angles: BTreeSet<_> = profile.angle_objects.values().copied().collect();
        let positions: BTreeSet<_> = profile
            .profile
            .body_types
            .keys()
            .filter(|id| local || !angles.contains(id))
            .copied()
            .collect();
        if self.profile.as_ref() != Some(&(profile.profile.code.clone(), profile.version.clone()))
            || self.local != Some(local)
            || self.positions != positions
        {
            return Err(WindowError::ProfileMismatch);
        }
        self.require_state("lunar_phase")?;
        self.require_state("sect")?;
        self.require_measure("lunar_phase/angle")?;
        self.require_measure("lunar_phase/distance_to_exact")?;
        for id in positions {
            let key = format!("position/{id}");
            self.require_state(&key)?;
            self.require_measure(&format!("{key}/longitude"))?;
            self.require_measure(&format!("{key}/sign_boundary_distance"))?;
            let class = profile.profile.body_types.get(&id);
            if matches!(
                class,
                Some(
                    crate::domain::ProfileBodyClass::Luminary
                        | crate::domain::ProfileBodyClass::PersonalPlanet
                        | crate::domain::ProfileBodyClass::SocialPlanet
                        | crate::domain::ProfileBodyClass::TranspersonalPlanet
                )
            ) {
                self.require_state(&format!("chain/{id}"))?;
                self.require_state(&format!("essential/{id}"))?;
                if local {
                    let dignity = format!("accidental/{id}");
                    self.require_state(&dignity)?;
                    self.require_measure(&format!("{dignity}/score"))?;
                    self.require_measure(&format!("{dignity}/delta"))?;
                }
            }
        }
        if local {
            for house in 1..=12 {
                let cusp = format!("cusp/{house}");
                self.require_state(&cusp)?;
                self.require_state(&format!("house_ruler/{house}"))?;
                self.require_measure(&format!("{cusp}/longitude"))?;
                self.require_measure(&format!("{cusp}/sign_boundary_distance"))?;
                self.require_measure(&format!("house_score/{house}/total"))?;
            }
        }
        self.validate_dependencies()
    }

    fn require_state(&self, key: &str) -> Result<(), WindowError> {
        let count: u64 = self
            .states
            .get(key)
            .ok_or(WindowError::InvalidFacts)?
            .iter()
            .map(|r| (r.last - r.first + 1) as u64)
            .sum();
        if count != self.seconds {
            return Err(WindowError::InvalidFacts);
        }
        Ok(())
    }

    fn require_measure(&self, key: &str) -> Result<(), WindowError> {
        let count: u64 = self
            .measures
            .get(key)
            .ok_or(WindowError::InvalidFacts)?
            .iter()
            .map(|r| (r.last.at - r.first.at + 1) as u64)
            .sum();
        if count != self.seconds {
            return Err(WindowError::InvalidFacts);
        }
        Ok(())
    }

    fn validate_dependencies(&self) -> Result<(), WindowError> {
        for (key, states) in &self.states {
            if key.starts_with("position/") {
                for field in ["speed", "latitude", "altitude"] {
                    if field == "altitude" && self.local != Some(true) {
                        continue;
                    }
                    self.validate_availability(key, states, field, |state| {
                        state.get("unknowns")?.get(field).map(|v| v.is_null())
                    })?;
                }
            }
            if key.starts_with("aspect/") {
                self.validate_availability(key, states, "strength", |state| {
                    state.get("strength_available")?.as_bool()
                })?;
            }
            let fields: &[&str] = if key.starts_with("aspect/") {
                &["orb"]
            } else if key.starts_with("house_score/") {
                &["contribution", "weight", "value"]
            } else if (key.starts_with("essential/") || key.starts_with("accidental/"))
                && key.matches('/').count() >= 2
            {
                &["strength"]
            } else {
                continue;
            };
            for field in fields {
                let runs = self
                    .measures
                    .get(&format!("{key}/{field}"))
                    .ok_or(WindowError::InvalidFacts)?;
                for state in states {
                    let count: i128 = runs
                        .iter()
                        .map(|r| {
                            let first = r.first.at.max(state.first);
                            let last = r.last.at.min(state.last);
                            (i128::from(last) - i128::from(first) + 1).max(0)
                        })
                        .sum();
                    if count != i128::from(state.last) - i128::from(state.first) + 1 {
                        return Err(WindowError::InvalidFacts);
                    }
                }
            }
        }
        Ok(())
    }

    fn validate_availability(
        &self,
        key: &str,
        states: &[StateRun],
        field: &str,
        available: impl Fn(&serde_json::Value) -> Option<bool>,
    ) -> Result<(), WindowError> {
        let runs = self.measures.get(&format!("{key}/{field}"));
        for state in states {
            let expected = available(&state.state).ok_or(WindowError::InvalidFacts)?;
            let count: i128 = runs
                .into_iter()
                .flatten()
                .map(|run| {
                    let first = run.first.at.max(state.first);
                    let last = run.last.at.min(state.last);
                    (i128::from(last) - i128::from(first) + 1).max(0)
                })
                .sum();
            let length = i128::from(state.last) - i128::from(state.first) + 1;
            if count != if expected { length } else { 0 } {
                return Err(WindowError::InvalidFacts);
            }
        }
        Ok(())
    }

    /// Nombre de secondes effectivement observées.
    pub fn observed_seconds(&self) -> u64 {
        self.seconds
    }

    /// Segments UTC inclusifs, ordonnés et disjoints, en secondes Unix.
    pub fn spans(&self) -> &[(i64, i64)] {
        &self.spans
    }

    pub fn observe(
        &mut self,
        instant: DateTime<Utc>,
        facts: &CalculatedChartFacts,
        profile: &CalculationProfileSnapshot,
        geometry: Option<&GeometricEvidence>,
    ) -> Result<(), WindowError> {
        if instant.timestamp_subsec_nanos() != 0 {
            return Err(WindowError::FractionalSecond);
        }
        let second = instant.timestamp();
        if self.last.is_some_and(|last| second <= last) {
            return Err(WindowError::Unordered);
        }
        let sample = instant::sample(second, facts, profile, geometry)?;
        self.merge(sample)
    }

    pub fn merge(&mut self, other: Self) -> Result<(), WindowError> {
        if other.first.is_none() {
            return Ok(());
        }
        if self.last.zip(other.first).is_some_and(|(a, b)| a >= b) {
            return Err(WindowError::Unordered);
        }
        if self.profile.is_some() && self.profile != other.profile {
            return Err(WindowError::ProfileMismatch);
        }
        if self.local.is_some() && (self.local != other.local || self.positions != other.positions)
        {
            return Err(WindowError::ProfileMismatch);
        }
        self.local = other.local;
        self.positions = other.positions;
        for (first, last) in other.spans {
            if let Some(span) = self.spans.last_mut() {
                if span.1.checked_add(1) == Some(first) {
                    span.1 = last;
                    continue;
                }
            }
            self.spans.push((first, last));
        }
        self.profile = other.profile;
        self.first = self.first.or(other.first);
        self.last = other.last;
        self.seconds += other.seconds;
        for (key, runs) in other.states {
            series::append_states(self.states.entry(key).or_default(), runs);
        }
        for (key, runs) in other.measures {
            series::append_measures(self.measures.entry(key).or_default(), runs);
        }
        Ok(())
    }

    pub fn finish(self) -> Result<WindowSummary, WindowError> {
        Ok(WindowSummary {
            profile: self.profile.ok_or(WindowError::Empty)?,
            first_second: self.first.ok_or(WindowError::Empty)?,
            last_second: self.last.ok_or(WindowError::Empty)?,
            observed_seconds: self.seconds,
            states: self.states,
            measures: self.measures,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AccumulatorWire {
    profile: Option<(String, String)>,
    first: Option<i64>,
    last: Option<i64>,
    seconds: u64,
    spans: Vec<(i64, i64)>,
    local: Option<bool>,
    positions: BTreeSet<i32>,
    states: BTreeMap<String, Vec<StateRun>>,
    measures: BTreeMap<String, Vec<MeasureRun>>,
}

impl TryFrom<AccumulatorWire> for WindowAccumulator {
    type Error = &'static str;

    fn try_from(wire: AccumulatorWire) -> Result<Self, Self::Error> {
        if wire.seconds == 0 {
            if wire.profile.is_some()
                || wire.first.is_some()
                || wire.last.is_some()
                || wire.local.is_some()
                || !wire.positions.is_empty()
                || !wire.spans.is_empty()
                || !wire.states.is_empty()
                || !wire.measures.is_empty()
            {
                return Err("invalid empty window");
            }
        } else {
            let profile = wire.profile.as_ref().ok_or("missing profile")?;
            if profile.0.is_empty()
                || profile.1.is_empty()
                || wire.local.is_none()
                || wire.spans.first().map(|s| s.0) != wire.first
                || wire.spans.last().map(|s| s.1) != wire.last
            {
                return Err("invalid window bounds or profile");
            }
            let mut count = 0u64;
            let mut previous = None;
            for &(first, last) in &wire.spans {
                if first > last
                    || previous.is_some_and(|p: i64| p.checked_add(1).is_none_or(|n| n >= first))
                {
                    return Err("invalid window spans");
                }
                let length = i128::from(last) - i128::from(first) + 1;
                count = count
                    .checked_add(u64::try_from(length).map_err(|_| "invalid span length")?)
                    .ok_or("invalid count")?;
                previous = Some(last);
            }
            if count != wire.seconds {
                return Err("invalid count");
            }
            validate_tracks(&wire)?;
        }
        Ok(Self {
            profile: wire.profile,
            first: wire.first,
            last: wire.last,
            seconds: wire.seconds,
            spans: wire.spans,
            local: wire.local,
            positions: wire.positions,
            states: wire.states,
            measures: wire.measures,
        })
    }
}

fn contains_span(spans: &[(i64, i64)], first: i64, last: i64) -> bool {
    first <= last && spans.iter().any(|&(a, b)| a <= first && last <= b)
}

fn validate_tracks(wire: &AccumulatorWire) -> Result<(), &'static str> {
    if wire.positions.is_empty()
        || wire
            .positions
            .iter()
            .any(|id| !wire.states.contains_key(&format!("position/{id}")))
    {
        return Err("missing positions");
    }
    if wire.local == Some(false)
        && wire.states.keys().any(|key| {
            key.starts_with("cusp/")
                || key.starts_with("house_ruler/")
                || key.starts_with("house_score/")
                || key.starts_with("accidental/")
        })
    {
        return Err("unexpected local facts");
    }
    if wire.local == Some(true)
        && (1..=12).any(|n| {
            !wire.states.contains_key(&format!("cusp/{n}"))
                || !wire.states.contains_key(&format!("house_ruler/{n}"))
        })
    {
        return Err("missing local facts");
    }
    for (key, runs) in &wire.states {
        let mut previous = None;
        let mut count = 0i128;
        for run in runs {
            if !contains_span(&wire.spans, run.first, run.last)
                || previous.is_some_and(|p| p >= run.first)
                || !run.state.is_object()
            {
                return Err("invalid state run");
            }
            count += i128::from(run.last) - i128::from(run.first) + 1;
            previous = Some(run.last);
        }
        if runs.is_empty() || (key.starts_with("position/") && count != i128::from(wire.seconds)) {
            return Err("incomplete position");
        }
        if key.starts_with("position/") && !wire.measures.contains_key(&format!("{key}/longitude"))
        {
            return Err("missing longitude");
        }
    }
    for runs in wire.measures.values() {
        let mut previous = None;
        if runs.is_empty() {
            return Err("empty measure");
        }
        for run in runs {
            if !contains_span(&wire.spans, run.first.at, run.last.at)
                || previous.is_some_and(|p| p >= run.first.at)
                || [run.first, run.last, run.minimum, run.maximum]
                    .iter()
                    .any(|p| {
                        !p.value.is_finite()
                            || p.at < run.first.at
                            || p.at > run.last.at
                            || (!run.circular && p.turns != 0)
                    })
                || run.minimum.unwrapped() > run.maximum.unwrapped()
                || run.first.unwrapped() < run.minimum.unwrapped()
                || run.first.unwrapped() > run.maximum.unwrapped()
                || run.last.unwrapped() < run.minimum.unwrapped()
                || run.last.unwrapped() > run.maximum.unwrapped()
            {
                return Err("invalid measure run");
            }
            previous = Some(run.last.at);
        }
    }
    Ok(())
}
