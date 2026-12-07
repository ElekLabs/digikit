//! The position of a scenario the engine replays from launch.

use std::time::Instant;

use digi_coupled::scenario::Scenario;

pub struct ScenarioRun {
    pub scenario: Scenario,
    pub next: usize,
    pub started: Option<Instant>,
}

impl ScenarioRun {
    pub fn new(scenario: Scenario) -> Self {
        Self {
            scenario,
            next: 0,
            started: None,
        }
    }
}
