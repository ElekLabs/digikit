//! The controller thread: the loop that serves commands, advances the guest by one chunk and watches its health.

use super::*;

impl Controller {
    /// Tell `Handle::working` whether a job is running.
    fn publish_working(&self) {
        let working = self.job.is_some() || self.card_job.is_some() || self.patch_job.is_some();
        self.working.store(working, Ordering::Relaxed);
    }

    pub(super) fn run(mut self) {
        while !self.quit {
            self.publish_working();
            self.poll_card();
            self.poll_patch();
            self.mirror_tick();
            if self.reset_pending && self.job.is_none() && self.patch_job.is_none() {
                self.reset_pending = false;
                self.soft_reset();
            }
            // While a card or a patched MAIN boots on its worker thread the
            // running guest waits.
            let carding = self.card_job.is_some() || self.patch_job.is_some();
            let busy = self.runtime.is_some()
                && (self.job.is_some() || (self.mode == Mode::Free && !carding));
            let command = if busy {
                if self.job.is_none()
                    && (self.runtime.as_ref().is_some_and(Runtime::audio_ahead)
                        || self.must_wait_for_clock())
                {
                    // Free running with the audio queue at its target, or (no audio) ahead of the wall clock: wait for
                    // a command instead of stepping.
                    match self.rx.recv_timeout(std::time::Duration::from_millis(1)) {
                        Ok(command) => Some(command),
                        Err(mpsc::RecvTimeoutError::Timeout) => continue,
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                } else {
                    match self.rx.try_recv() {
                        Ok(command) => Some(command),
                        Err(mpsc::TryRecvError::Empty) => None,
                        Err(mpsc::TryRecvError::Disconnected) => break,
                    }
                }
            } else if carding {
                match self.rx.recv_timeout(Duration::from_millis(50)) {
                    Ok(command) => Some(command),
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            } else if self.mirror.as_ref().is_some_and(Mirror::pending) {
                // a card write waits for its quiet period: wake up to mirror the store
                match self.rx.recv_timeout(Duration::from_millis(100)) {
                    Ok(command) => Some(command),
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            } else {
                match self.rx.recv() {
                    Ok(command) => Some(command),
                    Err(_) => break,
                }
            };
            match command {
                Some(command) => self.command(command),
                None => self.advance(),
            }
        }
        // The handle went away without a `quit` (the desktop window closed): the card is still live.
        self.finish_card();
        if let Some(job) = self.job.take() {
            let _ = job
                .reply
                .send(Err(RpcError::io("controller stopped during a job")));
        }
        if let Some(job) = self.patch_job.take() {
            job.cancel.store(true, Ordering::Relaxed);
            let _ = job
                .reply
                .send(Err(RpcError::io("controller stopped during a cold boot")));
        }
    }

    /// Feed one chunk's status to the health watcher and emit its alerts.
    /// The DSP halt flag is read every 16th call (it needs the audio session).
    pub(super) fn watch(&mut self, status: &elektron_native_boot::Status) {
        self.health_tick = self.health_tick.wrapping_add(1);
        let sample = self.health_tick % 16 == 1;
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
        let obs = health::Observation {
            elapsed,
            instr_per_ms: self.runtime.as_ref().map_or(0, |r| r.cf_ips() / 1000),
            hits: status.mainloop_hits,
            main_ui: status.main_ui_reached,
            cpu_running: status.cpu_state == "running",
            error: status.error.clone(),
            dsp_halted,
            sink_underruns,
        };
        if status.soft_reset && !self.reset_pending && self.patch_job.is_none() {
            self.reset_pending = true;
        }
        for alert in self.health.observe(self.epoch, &obs) {
            match alert {
                Alert::Fault(error) => self.emit(
                    "fault",
                    json!({"error": error, "pc": status.pc, "cpu_state": status.cpu_state}),
                ),
                Alert::Halt(reason) => self.emit("halt", json!({"reason": reason})),
                Alert::Stall { hits, stalled_ms } => self.emit(
                    "stall",
                    json!({"mainloop_hits": hits, "stalled_ms": stalled_ms, "pc": status.pc,
                           "cpu_state": status.cpu_state}),
                ),
                Alert::StallEnd { hits } => self.emit("stall.end", json!({"mainloop_hits": hits})),
                Alert::Underrun { new, total } => {
                    self.emit("underrun", json!({"new": new, "total": total}))
                }
            }
        }
        if status.guard_hits > 0 {
            let firsts = self
                .runtime
                .as_mut()
                .map(|r| r.take_guard_first_hits())
                .unwrap_or_default();
            for hit in firsts {
                self.emit(
                    "guard",
                    json!({"label": hit.label, "pc": hit.pc, "addr": hit.addr, "size": hit.size,
                           "hit_icount": hit.icount, "total": status.guard_hits}),
                );
            }
        }
    }

    pub(super) fn emit(&self, kind: &str, data: Value) {
        let (icount, elapsed) = self
            .runtime
            .as_ref()
            .map_or((0, 0), |r| (r.icount(), r.elapsed_emulated()));
        let mut event = json!({
            "kind": kind, "session": self.session, "epoch": self.epoch,
            "icount": icount, "elapsed": elapsed,
        });
        if let Value::Object(map) = data {
            for (key, value) in map {
                event[key] = value;
            }
        }
        self.events.emit(event);
    }

    pub(super) fn envelope(&self, mut result: Value) -> Value {
        let (icount, elapsed) = self
            .runtime
            .as_ref()
            .map_or((0, 0), |r| (r.icount(), r.elapsed_emulated()));
        if !result.is_object() {
            result = json!({ "value": result });
        }
        result["session"] = self.session.into();
        result["epoch"] = self.epoch.into();
        result["icount"] = icount.into();
        result["elapsed"] = elapsed.into();
        result["mode"] = self.mode.name().into();
        result
    }

    /// One chunk of the active job, or of free running.
    fn advance(&mut self) {
        if let Err(error) = self.fire_due() {
            self.finish_job(Err(error));
            return;
        }
        if let Some(done) = self.job_progress() {
            self.finish_job(done);
            return;
        }
        let Some(runtime) = self.runtime.as_mut() else {
            return;
        };
        let icount = runtime.icount();
        let mut budget = u64::from(STEP_CHUNK);
        if let Some(job) = &self.job {
            budget = budget.min(match &job.kind {
                JobKind::Steps { end } => end.saturating_sub(icount),
                JobKind::Until(Until::Elapsed(n)) => runtime.instructions_until(*n),
                JobKind::Until(Until::Icount(n)) => n.saturating_sub(icount),
                JobKind::Until(Until::Frames(_)) => budget,
                JobKind::Boot { limit, .. } => limit.saturating_sub(icount),
                JobKind::Checkpoint(job) => job.budget(icount),
            });
        }
        if let Some(next) = self.schedule.first() {
            budget = budget.min(runtime.instructions_until(next.at));
        }
        let snapshot = runtime.step_chunk(budget.max(1) as u32);
        self.watch(&snapshot.status);
        if snapshot.frame.is_some() {
            self.held_frame = snapshot.frame.clone();
        }
        if let Some(leds) = &snapshot.leds {
            self.held_leds = Some((leds.clone(), snapshot.rgb.clone()));
        }
        if let Some(error) = snapshot.status.error.clone() {
            self.finish_job(Err(RpcError::new(code::GUEST_FAULT, error)));
            self.mode = Mode::Paused;
            self.reset_pending = false;
            return;
        }
        if let Some(error) = self.card_error() {
            self.finish_job(Err(RpcError::io(format!("card image read: {error}"))));
            self.mode = Mode::Paused;
            self.reset_pending = false;
            return;
        }
        self.handle_reset();
    }
}

#[cfg(all(test, feature = "sharc"))]
mod tests;
