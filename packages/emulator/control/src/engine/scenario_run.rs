//! The position of a scenario the engine replays from launch.

use std::time::Instant;

use digi_coupled::scenario::Scenario;

pub(crate) struct ScenarioRun {
    pub(crate) scenario: Scenario,
    pub(crate) next: usize,
    pub(crate) started: Option<Instant>,
}

impl ScenarioRun {
    pub(crate) fn new(scenario: Scenario) -> Self {
        Self {
            scenario,
            next: 0,
            started: None,
        }
    }
}
