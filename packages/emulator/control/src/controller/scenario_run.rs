//! A scenario the controller replays from launch: its setup, its parsing and the position of the run.

use super::*;

/// A scenario to run in the `Step` path (the desktop `--scenario` mode); the
/// controller raises `scenario.done` when it ends.
pub struct ScenarioSetup {
    pub scenario: Scenario,
}

pub fn load_scenario(spec: &str) -> Result<Scenario, String> {
    if Path::new(spec).is_file() {
        let text = std::fs::read_to_string(spec).map_err(|e| format!("scenario file: {e}"))?;
        let value: Value =
            serde_json::from_str(&text).map_err(|e| format!("scenario file: {e}"))?;
        let found = scenario::find_scenario(&value)
            .ok_or("scenario file has no scenario (need \"scenarios\" or a scenario object)")?;
        scenario::parse_scenario(found)
    } else {
        scenario::parse_scenarios(scenario::DEFAULT_SCENARIOS)?
            .into_iter()
            .find(|candidate| candidate.name == spec)
            .ok_or_else(|| format!("unknown scenario: {spec}"))
    }
}

pub(super) struct ScenarioRun {
    pub(super) scenario: Scenario,
    pub(super) next: usize,
    pub(super) started: Option<Instant>,
}
