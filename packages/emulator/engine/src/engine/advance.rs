//! Advancing the guest by one chunk, and the health figures of that chunk for the plumbing's observers.

use elektron_native_boot::Status;

use super::*;

/// What one chunk of the guest produced, for the plumbing's health watch.
pub struct Chunk<'a> {
    pub stamp: Stamp,
    pub status: &'a Status,
    /// ColdFire instructions since the session began.
    pub elapsed: u64,
    /// Emulated ColdFire instructions per millisecond.
    pub instr_per_ms: u64,
    /// The DSP halt reason; read every 16th chunk.
    pub dsp_halted: Option<String>,
    /// Underruns of the audio sink since the session began; read every 16th chunk.
    pub sink_underruns: Option<u64>,
    /// The guest woke from the idle gate before this chunk: the sink ran dry while it stood, which is no underrun to report.
    pub woke: bool,
}

/// How a chunk of a job or of free running went.
pub enum Stepped {
    /// No runtime to step.
    Nothing,
    /// The guest faulted with this error; the plumbing finishes the job, then pauses the run.
    Faulted(String),
    Stepped,
}

/// What a webview step request found.
pub enum UiStep {
    /// Something else advances the guest: the status, polled, with the held frame and LEDs given.
    Reported(Snapshot),
    /// The chunk the request stepped: the plumbing checks the card, then calls `Engine::give`.
    Stepped(Snapshot),
}

impl Engine {
    /// Feed one chunk's status to the observer, and report the guard hits it caused. The DSP halt flag and the sink underruns are read
    /// every 16th call (they need the audio session). `patch_booting`: a patched boot runs on its worker, which handles a guest reset
    /// itself.
    pub fn watch(&mut self, status: &Status, patch_booting: bool, observe: &mut dyn FnMut(&Chunk)) {
        self.chunk_tick = self.chunk_tick.wrapping_add(1);
        let woke = self.take_woke();
        let sample = woke || self.chunk_tick % 16 == 1;
        let dsp_halted = if sample {
            self.runtime.as_ref().and_then(dsp_halted)
        } else {
            None
        };
        let sink_underruns = if sample {
            self.runtime.as_ref().and_then(sink_underruns)
        } else {
            None
        };
        let elapsed = self
            .runtime
            .as_ref()
            .map_or(0, Runtime::elapsed_instructions);
        let instr_per_ms = self.runtime.as_ref().map_or(0, |r| r.cf_ips() / 1000);
        if status.soft_reset && !self.reset_pending && !patch_booting {
            self.reset_pending = true;
        }
        observe(&Chunk {
            stamp: self.stamp(),
            status,
            elapsed,
            instr_per_ms,
            dsp_halted,
            sink_underruns,
            woke,
        });
        if status.guard_hits > 0 {
            let firsts = self
                .runtime
                .as_mut()
                .map(|r| r.take_guard_first_hits())
                .unwrap_or_default();
            for hit in firsts {
                self.emit(EngineEvent::Guard {
                    label: hit.label,
                    pc: hit.pc,
                    addr: hit.addr,
                    size: hit.size,
                    hit_icount: hit.icount,
                    total: status.guard_hits,
                });
            }
        }
    }

    /// One chunk of the active job, or of free running.
    pub fn step_chunk(&mut self, patch_booting: bool, observe: &mut dyn FnMut(&Chunk)) -> Stepped {
        let Some(runtime) = self.runtime.as_mut() else {
            return Stepped::Nothing;
        };
        let icount = runtime.icount();
        let mut budget = u64::from(STEP_CHUNK);
        if let Some(job) = &self.job {
            budget = budget.min(match &job.kind {
                JobKind::Steps { end } => end.saturating_sub(icount),
                JobKind::Until(Until::Elapsed(n)) => runtime.instructions_until(*n),
                JobKind::Until(Until::Icount(n)) => n.saturating_sub(icount),
                JobKind::Until(Until::Frames(_)) => budget,
                JobKind::Sample(sampler) => runtime.instructions_until(sampler.next_at()),
                JobKind::Boot { limit, .. } => limit.saturating_sub(icount),
                JobKind::Checkpoint(job) => job.budget(icount),
            });
        }
        if let Some(next) = self.schedule.first() {
            budget = budget.min(runtime.instructions_until(next.at));
        }
        let snapshot = runtime.step_chunk(budget.max(1) as u32);
        self.watch(&snapshot.status, patch_booting, observe);
        self.observe_idle(&snapshot.status);
        self.held.keep(&snapshot);
        match snapshot.status.error {
            Some(error) => Stepped::Faulted(error),
            None => Stepped::Stepped,
        }
    }

    /// Stop the run: paused, and no pending reset.
    pub fn pause_run(&mut self) {
        self.mode = Mode::Paused;
        self.reset_pending = false;
    }

    /// Give the webview the frame and LEDs a control chunk held back, with `snapshot`.
    pub fn give(&mut self, snapshot: Snapshot) -> Snapshot {
        self.held.give(snapshot)
    }

    /// The current snapshot with the held frame and LEDs, or `None` without a runtime.
    pub fn ui_snapshot(&mut self) -> Option<Snapshot> {
        let snapshot = self.runtime.as_mut().map(Runtime::snapshot)?;
        Some(self.held.give(snapshot))
    }

    /// `Command::Step`: report when something else advances the guest, else step one chunk.
    pub fn ui_step(
        &mut self,
        budget: u32,
        patch_booting: bool,
        observe: &mut dyn FnMut(&Chunk),
    ) -> Result<UiStep, String> {
        if self.runtime.is_none() {
            return Err("No firmware selected".into());
        }
        if self.mode == Mode::Free && self.job.is_none() {
            // Do not wait for the DSP frames in flight while free running.
            let snapshot = self.runtime.as_mut().expect("runtime").peek();
            let mut snapshot = self.held.give(snapshot);
            snapshot.polled = true;
            return Ok(UiStep::Reported(snapshot));
        }
        if self.mode != Mode::Ui || self.job.is_some() {
            let mut snapshot = self.ui_snapshot().ok_or("No firmware selected")?;
            snapshot.polled = true;
            return Ok(UiStep::Reported(snapshot));
        }
        let mut budget = budget;
        if self.scenario_run.is_some() {
            budget = self.scenario_tick(budget)?;
        }
        let runtime = self.runtime.as_mut().expect("runtime");
        let snapshot = runtime.step_chunk(budget.min(STEP_CHUNK));
        self.watch(&snapshot.status, patch_booting, observe);
        Ok(UiStep::Stepped(snapshot))
    }

    /// `Command::Button` and `Command::Turn`: act on the runtime, answer with the snapshot.
    pub fn ui_input(
        &mut self,
        action: impl FnOnce(&mut Runtime) -> Result<(), String>,
    ) -> Result<Snapshot, String> {
        let runtime = self
            .runtime
            .as_mut()
            .ok_or_else(|| "No firmware selected".to_string())?;
        action(runtime)?;
        let snapshot = runtime.snapshot();
        Ok(self.held.give(snapshot))
    }

    /// `Command::Tap`: press, run for `hold` instructions, release.
    pub fn ui_tap(&mut self, code: u8, hold: u32) -> Result<Snapshot, String> {
        let runtime = self
            .runtime
            .as_mut()
            .ok_or_else(|| "No firmware selected".to_string())?;
        runtime.button(code, true)?;
        let held = (hold.clamp(1, 100_000_000)) as u64;
        let initial = runtime.snapshot();
        let start = initial.status.icount;
        let mut status = initial.status;
        let mut frame = initial.frame;
        let mut leds = initial.leds;
        let mut rgb = initial.rgb;
        let result = loop {
            let remaining = held.saturating_sub(status.icount.saturating_sub(start));
            if remaining == 0 {
                break Ok(Snapshot {
                    status,
                    frame,
                    leds,
                    rgb,
                    polled: false,
                });
            }
            let snapshot = runtime.step_chunk(remaining.min(u64::from(STEP_CHUNK)) as u32);
            if let Some(error) = snapshot.status.error.clone() {
                break Err(error);
            }
            status = snapshot.status;
            if snapshot.frame.is_some() {
                frame = snapshot.frame;
            }
            if snapshot.leds.is_some() {
                leds = snapshot.leds;
                rgb = snapshot.rgb;
            }
        };
        let released = runtime.button(code, false);
        match (result, released) {
            (Ok(snapshot), Ok(())) => Ok(self.held.give(snapshot)),
            (Err(error), _) | (_, Err(error)) => Err(error),
        }
    }
}
