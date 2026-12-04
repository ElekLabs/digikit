//! Input: buttons, knobs and taps, placed now or at an emulated time.

use super::*;

impl Engine {
    /// Fire now (no `at`, or already due) or queue for `at`; the instruction count the input lands at.
    pub(crate) fn place_input(&mut self, at: Option<u64>, action: Action) -> EngineResult<u64> {
        let runtime = self.runtime.as_mut().ok_or_else(EngineError::no_firmware)?;
        let elapsed = runtime.elapsed_emulated();
        match at {
            None => {
                scenario::fire(runtime, action).map_err(EngineError::bad_params)?;
                Ok(elapsed)
            }
            Some(at) if at < elapsed => Err(EngineError::bad_params(format!(
                "at_instr {at} is in the past (elapsed {elapsed})"
            ))),
            Some(at) if at == elapsed => {
                scenario::fire(runtime, action).map_err(EngineError::bad_params)?;
                Ok(at)
            }
            Some(at) => {
                let index = self.schedule.partition_point(|s| s.at <= at);
                self.schedule.insert(index, Scheduled { at, action });
                Ok(at)
            }
        }
    }

    /// Press a button, hold it for `hold` instructions and release it: `(pressed at, released at)`.
    pub(crate) fn tap(&mut self, code: u8, hold: u64, at: Option<u64>) -> EngineResult<(u64, u64)> {
        let down = self.place_input(at, Action::Button { code, down: true })?;
        let up = self.place_input(Some(down + hold), Action::Button { code, down: false })?;
        Ok((down, up))
    }

    /// Place scenario events given at instruction counts; how many were placed.
    pub(crate) fn place_events(&mut self, events: Vec<scenario::Event>) -> EngineResult<usize> {
        let mut placed = 0;
        for event in events {
            match event.when {
                scenario::When::Instr(at) => {
                    self.place_input(Some(at), event.action)?;
                    placed += 1;
                }
                scenario::When::Frames(_) => {
                    return Err(EngineError::bad_params(
                        "input.schedule takes at_instr events",
                    ));
                }
            }
        }
        Ok(placed)
    }

    /// The inputs the runtime recorded, as a scenario.
    pub(crate) fn recorded_scenario(&mut self) -> EngineResult<Value> {
        self.with_runtime(|r| Ok(json!(r.recorded_scenario())))
    }
}
