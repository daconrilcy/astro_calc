use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateRun {
    pub first: i64,
    pub last: i64,
    pub state: Value,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeasurePoint {
    pub at: i64,
    pub value: f64,
    pub turns: i64,
}

impl MeasurePoint {
    pub fn unwrapped(self) -> f64 {
        self.value + self.turns as f64 * 360.0
    }

    fn shift(&mut self, turns: i64) {
        self.turns += turns;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeasureRun {
    pub first: MeasurePoint,
    pub last: MeasurePoint,
    pub minimum: MeasurePoint,
    pub maximum: MeasurePoint,
    pub circular: bool,
}

impl MeasureRun {
    pub(super) fn single(second: i64, value: f64, circular: bool) -> Self {
        let point = MeasurePoint {
            at: second,
            value,
            turns: 0,
        };
        Self {
            first: point,
            last: point,
            minimum: point,
            maximum: point,
            circular,
        }
    }

    fn extend(&mut self, mut next: Self) {
        if self.circular {
            let turns = self.last.turns
                + ((self.last.value - next.first.value) / 360.0).round() as i64
                - next.first.turns;
            next.first.shift(turns);
            next.last.shift(turns);
            next.minimum.shift(turns);
            next.maximum.shift(turns);
        }
        if next.minimum.unwrapped() < self.minimum.unwrapped() {
            self.minimum = next.minimum;
        }
        if next.maximum.unwrapped() > self.maximum.unwrapped() {
            self.maximum = next.maximum;
        }
        self.last = next.last;
    }
}

pub(super) fn append_states(runs: &mut Vec<StateRun>, next: Vec<StateRun>) {
    for run in next {
        if let Some(last) = runs.last_mut() {
            if last.last.checked_add(1) == Some(run.first) && last.state == run.state {
                last.last = run.last;
                continue;
            }
        }
        runs.push(run);
    }
}

pub(super) fn append_measures(runs: &mut Vec<MeasureRun>, next: Vec<MeasureRun>) {
    for run in next {
        if let Some(last) = runs.last_mut() {
            if last.last.at.checked_add(1) == Some(run.first.at) && last.circular == run.circular {
                last.extend(run);
                continue;
            }
        }
        runs.push(run);
    }
}
