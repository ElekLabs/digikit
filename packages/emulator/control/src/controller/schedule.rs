//! Inputs scheduled at an emulated frame.

use super::*;

/// Guest instructions NO is held when the controller closes the boot modal.
const NO_HOLD: u64 = 2_000_000;

pub(super) struct Scheduled {
    pub(super) at: u64,
    pub(super) action: Action,
}

impl Controller {
    /// The desktop `--scenario` mode: fire due events, finish the run with a
    /// `scenario.done` event, and clip the chunk so exact events land exactly.
    pub(super) fn scenario_tick(&mut self, mut budget: u32) -> Result<u32, String> {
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
            self.emit("scenario.done", json!({"report": report}));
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

    pub(super) fn fire_due(&mut self) -> Result<(), RpcError> {
        if self.auto_no && self.runtime.as_mut().is_some_and(|r| r.status().ready) {
            self.auto_no = false;
            let elapsed = self.runtime.as_ref().map_or(0, Runtime::elapsed_emulated);
            self.place_input(
                None,
                Action::Button {
                    code: 12,
                    down: true,
                },
            )?;
            self.place_input(
                Some(elapsed + NO_HOLD),
                Action::Button {
                    code: 12,
                    down: false,
                },
            )?;
        }
        let Some(runtime) = self.runtime.as_mut() else {
            return Ok(());
        };
        let elapsed = runtime.elapsed_emulated();
        while self.schedule.first().is_some_and(|s| s.at <= elapsed) {
            let due = self.schedule.remove(0);
            scenario::fire(runtime, due.action).map_err(RpcError::bad_params)?;
        }
        Ok(())
    }

    pub(super) fn rpc_schedule(&mut self, p: &Params) -> RpcResult {
        let events = p
            .get("events")
            .and_then(Value::as_array)
            .ok_or_else(|| RpcError::bad_params("events must be an array"))?;
        let parsed = scenario::parse_scenario(&json!({
            "name": "schedule", "instructions": 1, "events": events,
        }))
        .map_err(RpcError::bad_params)?;
        let mut placed = 0;
        for event in parsed.events {
            match event.when {
                scenario::When::Instr(at) => {
                    self.place_input(Some(at), event.action)?;
                    placed += 1;
                }
                scenario::When::Frames(_) => {
                    return Err(RpcError::bad_params("input.schedule takes at_instr events"));
                }
            }
        }
        Ok(json!({"placed": placed}))
    }

    pub(super) fn rpc_recorded(&mut self) -> RpcResult {
        self.with_runtime(|r| Ok(json!({"scenario": r.recorded_scenario()})))
    }
}
