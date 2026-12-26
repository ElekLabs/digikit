//! Inputs scheduled at an emulated time, and the desktop's scenario replay.

use super::*;

/// Guest instructions NO is held when the engine closes the boot modal.
const NO_HOLD: u64 = 2_000_000;

pub struct Scheduled {
    /// The instruction count it fires at, not a time since ready: `rebase_clock` restarts that clock while inputs wait.
    pub icount: u64,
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

    /// Press NO when the runtime asked for it and is ready.
    pub(in crate::engine) fn press_auto_no(&mut self) -> EngineResult<()> {
        if self.auto_no && self.runtime.as_mut().is_some_and(|r| r.status().ready) {
            // Consumed first: a device without a NO key reports once, not on every pump.
            self.auto_no = false;
            let runtime = self.runtime.as_ref().expect("checked ready above");
            let presses = auto_no_inputs(runtime.no_button(), runtime.elapsed_emulated())?;
            for (at, action) in presses {
                self.place_input(at, action)?;
            }
        }
        Ok(())
    }

    /// Press the NO that is waiting for a ready runtime, and fire the scheduled inputs that are due. While a boot job runs, the NO is
    /// the job's to press when it ends (`advance`): its snapshot must not hold a key down.
    pub fn fire_due(&mut self) -> EngineResult<()> {
        let booting = matches!(
            self.job.as_ref().map(|job| &job.kind),
            Some(JobKind::Boot { .. })
        );
        if !booting {
            self.press_auto_no()?;
        }
        let Some(runtime) = self.runtime.as_mut() else {
            return Ok(());
        };
        let icount = runtime.icount();
        while self.schedule.first().is_some_and(|s| s.icount <= icount) {
            let due = self.schedule.remove(0);
            scenario::fire(runtime, due.action).map_err(EngineError::bad_params)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
