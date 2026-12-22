//! Inputs scheduled at an emulated time, and the desktop's scenario replay.

use super::*;

/// Guest instructions NO is held when the engine closes the boot modal.
const NO_HOLD: u64 = 2_000_000;

pub struct Scheduled {
    pub at: u64,
    pub action: Action,
}

/// The press and the scheduled release of NO that close the boot dialog: the device's own NO code (`PanelProfile::no_button`), held
/// `NO_HOLD` instructions from `elapsed`. A device without a NO key is an error.
fn auto_no_inputs(
    no: Result<u8, String>,
    elapsed: u64,
) -> EngineResult<[(Option<u64>, Action); 2]> {
    let code = no.map_err(EngineError::bad_params)?;
    Ok([
        (None, Action::Button { code, down: true }),
        (
            Some(elapsed + NO_HOLD),
            Action::Button { code, down: false },
        ),
    ])
}

impl Engine {
    /// The desktop `--scenario` mode: fire due events, finish the run with a `scenario.done` event, and clip the chunk so exact
    /// events land exactly.
    pub(in crate::engine) fn scenario_tick(&mut self, mut budget: u32) -> Result<u32, String> {
        use scenario::When;
        let (Some(runtime), Some(run)) = (self.runtime.as_mut(), self.scenario_run.as_mut()) else {
            return Ok(budget);
        };
        if run.started.is_none() {
            // the file's instruction counts are authored at the base rate: scale them to this runtime's
            run.scenario = run.scenario.clone().at_rate(runtime.cf_ips());
        }
        let started = *run.started.get_or_insert_with(Instant::now);
        let elapsed = runtime.elapsed_instructions();
        while let Some(event) = run.scenario.events.get(run.next).copied() {
            let due = match event.when {
                When::Instr(n) => elapsed >= n,
                When::Frames(n) => frames(runtime) >= n,
            };
            if !due {
                break;
            }
            scenario::fire(runtime, event.action)?;
            run.next += 1;
        }
        let done = run.scenario.instructions.is_some_and(|n| elapsed >= n)
            || run
                .scenario
                .seconds
                .is_some_and(|s| frames(runtime) as f64 >= s * scenario::FRAMES_PER_SECOND);
        if done {
            let report = json!({
                "scenario": run.scenario.name,
                "wall_seconds": started.elapsed().as_secs_f64(),
                "elapsed_instructions": elapsed,
                "audio": runtime.audio_status().unwrap_or(Value::Null),
                "diagnostics": runtime.diagnostics(),
            });
            self.scenario_run = None;
            self.emit(EngineEvent::ScenarioDone { report });
            return Ok(0);
        }
        if run.scenario.exact_events
            && let Some(event) = run.scenario.events.get(run.next)
            && let When::Instr(n) = event.when
            && n > elapsed
        {
            budget = budget.min(u32::try_from(n - elapsed).unwrap_or(u32::MAX));
        }
        Ok(budget)
    }

    /// Press NO once a runtime that asked for it is ready, and fire the scheduled inputs that are due.
    pub fn fire_due(&mut self) -> EngineResult<()> {
        if self.auto_no && self.runtime.as_mut().is_some_and(|r| r.status().ready) {
            // Consumed first: a device without a NO key reports once, not on every pump.
            self.auto_no = false;
            let runtime = self.runtime.as_ref().expect("checked ready above");
            let presses = auto_no_inputs(runtime.no_button(), runtime.elapsed_emulated())?;
            for (at, action) in presses {
                self.place_input(at, action)?;
            }
        }
        let Some(runtime) = self.runtime.as_mut() else {
            return Ok(());
        };
        let elapsed = runtime.elapsed_emulated();
        while self.schedule.first().is_some_and(|s| s.at <= elapsed) {
            let due = self.schedule.remove(0);
            scenario::fire(runtime, due.action).map_err(EngineError::bad_params)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_no_presses_the_devices_own_no_key_and_fails_without_one() {
        let registry = plusdrive_format::device_profile::Registry::load().unwrap();
        let no_of = |short: &str| {
            let device = registry
                .devices()
                .iter()
                .find(|d| d.short == short)
                .unwrap();
            device.panel.as_ref().unwrap().no_button()
        };
        // DT2 and DN2 keep NO at code 12; the Syntakt's is 28 and its code 12 is TRIG 12.
        assert_eq!(no_of("dt2"), Ok(12));
        assert_eq!(no_of("dn2"), Ok(12));
        assert_eq!(no_of("st"), Ok(28));
        let [(down_at, down), (up_at, up)] = auto_no_inputs(no_of("st"), 100).unwrap();
        assert_eq!((down_at, up_at), (None, Some(100 + NO_HOLD)));
        assert!(matches!(
            down,
            Action::Button {
                code: 28,
                down: true
            }
        ));
        assert!(matches!(
            up,
            Action::Button {
                code: 28,
                down: false
            }
        ));
        let missing = plusdrive_format::device_profile::PanelProfile {
            linear_channels: 6,
            encoders: 9,
            exceptions: Default::default(),
            no_code: None,
        };
        assert!(auto_no_inputs(missing.no_button(), 0).is_err());
    }
}
