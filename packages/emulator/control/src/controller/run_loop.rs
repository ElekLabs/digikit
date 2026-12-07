//! The controller thread: the loop that serves commands, advances the guest by one chunk and watches its health.

use super::*;

impl Controller {
    /// Tell `Handle::working` whether a job is running.
    fn publish_working(&self) {
        let working =
            self.engine.job.is_some() || self.card_job.is_some() || self.engine.patch_booting();
        self.working.store(working, Ordering::Relaxed);
    }

    pub(super) fn run(mut self) {
        while !self.quit {
            self.publish_working();
            self.poll_card();
            self.poll_patch();
            self.mirror_tick();
            if self.engine.reset_pending
                && self.engine.job.is_none()
                && !self.engine.patch_booting()
            {
                self.engine.reset_pending = false;
                self.soft_reset();
            }
            // While a card or a patched MAIN boots on its worker thread the
            // running guest waits.
            let carding = self.card_job.is_some() || self.engine.patch_booting();
            let busy = self.engine.runtime.is_some()
                && (self.engine.job.is_some() || (self.engine.mode == Mode::Free && !carding));
            let command = if busy {
                if self.engine.job.is_none()
                    && (self
                        .engine
                        .runtime
                        .as_ref()
                        .is_some_and(Runtime::audio_ahead)
                        || self.engine.must_wait_for_clock())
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
            } else if self.folder_state.mirror().is_some_and(Mirror::pending) {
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
        if let Some(ticket) = self.engine.drop_job()
            && let Some(reply) = self.replies.remove(&ticket)
        {
            let _ = reply.send(Err(RpcError::io("controller stopped during a job")));
        }
        if let Some(ticket) = self.engine.drop_patch()
            && let Some(reply) = self.replies.remove(&ticket)
        {
            let _ = reply.send(Err(RpcError::io("controller stopped during a cold boot")));
        }
    }

    /// Feed one chunk to the health watcher and emit its alerts.
    pub(super) fn observe(health: &mut Health, out: &EventOut, chunk: &Chunk) {
        let obs = health::Observation {
            elapsed: chunk.elapsed,
            instr_per_ms: chunk.instr_per_ms,
            hits: chunk.status.mainloop_hits,
            main_ui: chunk.status.main_ui_reached,
            cpu_running: chunk.status.cpu_state == "running",
            error: chunk.status.error.clone(),
            dsp_halted: chunk.dsp_halted.clone(),
            sink_underruns: chunk.sink_underruns,
        };
        let (pc, cpu_state) = (chunk.status.pc, chunk.status.cpu_state.to_string());
        for alert in health.observe(chunk.stamp.epoch, &obs) {
            let event = match alert {
                Alert::Fault(error) => EngineEvent::Fault {
                    error,
                    pc,
                    cpu_state: cpu_state.clone(),
                },
                Alert::Halt(reason) => EngineEvent::Halt { reason },
                Alert::Stall { hits, stalled_ms } => EngineEvent::Stall {
                    hits,
                    stalled_ms,
                    pc,
                    cpu_state: cpu_state.clone(),
                },
                Alert::StallEnd { hits } => EngineEvent::StallEnd { hits },
                Alert::Underrun { new, total } => EngineEvent::Underrun { new, total },
            };
            engine::EngineEvents::emit(out, chunk.stamp, event);
        }
    }

    pub(super) fn emit(&self, event: EngineEvent) {
        self.engine.emit(event);
    }

    pub(super) fn envelope(&self, mut result: Value) -> Value {
        let at = self.engine.stamp();
        if !result.is_object() {
            result = json!({ "value": result });
        }
        result["session"] = self.out.session().into();
        result["epoch"] = at.epoch.into();
        result["icount"] = at.icount.into();
        result["elapsed"] = at.elapsed.into();
        result["mode"] = self.engine.mode.name().into();
        result
    }

    /// One chunk of the active job, or of free running.
    fn advance(&mut self) {
        if let Err(error) = self.engine.fire_due() {
            self.finish_job(Err(error.into()));
            return;
        }
        if let Some(done) = self.job_progress() {
            self.finish_job(done);
            return;
        }
        let (health, out) = (&mut self.health, &self.out);
        let patch_booting = self.engine.patch_booting();
        match self.engine.step_chunk(patch_booting, &mut |chunk| {
            Self::observe(health, out, chunk)
        }) {
            engine::Stepped::Nothing => return,
            engine::Stepped::Faulted(error) => {
                self.finish_job(Err(RpcError::new(code::GUEST_FAULT, error)));
                self.engine.pause_run();
                return;
            }
            engine::Stepped::Stepped => {}
        }
        // split: phase 3
        if let Some(error) = self.card_error() {
            self.finish_job(Err(RpcError::io(format!("card image read: {error}"))));
            self.engine.pause_run();
            return;
        }
        self.handle_reset();
    }
}

#[cfg(all(test, feature = "sharc"))]
mod tests;
