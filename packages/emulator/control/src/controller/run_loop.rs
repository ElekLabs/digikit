//! The controller thread: the loop that serves commands, advances the guest by one chunk and watches its health.

use super::*;
use crate::engine::{Advance, Wait};

impl Controller {
    /// Tell `Handle::working` whether a job is running.
    fn publish_working(&self) {
        let working =
            self.engine.job_running() || self.card_job.is_some() || self.engine.patch_booting();
        self.working.store(working, Ordering::Relaxed);
    }

    pub(super) fn run(mut self) {
        while !self.quit {
            self.publish_working();
            self.poll_card();
            self.poll_patch();
            self.mirror_tick();
            if self.engine.take_reset_due() {
                self.soft_reset();
            }
            // While a card or a patched MAIN boots on its worker thread the running guest waits.
            let carding = self.card_job.is_some() || self.engine.patch_booting();
            let store_pending = self.folder_state.mirror().is_some_and(Mirror::pending);
            let command = match self.engine.wait_for(carding, store_pending) {
                Wait::Poll => match self.rx.try_recv() {
                    Ok(command) => Some(command),
                    Err(mpsc::TryRecvError::Empty) => None,
                    Err(mpsc::TryRecvError::Disconnected) => break,
                },
                Wait::Timeout(wait) => match self.rx.recv_timeout(wait) {
                    Ok(command) => Some(command),
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                },
                Wait::Block => match self.rx.recv() {
                    Ok(command) => Some(command),
                    Err(_) => break,
                },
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
            woke: chunk.woke,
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
        result["watch_seq"] = self.engine.watch_seq().into();
        result["mode"] = self.engine.mode().name().into();
        result
    }

    /// One chunk of the active job, or of free running.
    fn advance(&mut self) {
        let (health, out) = (&mut self.health, &self.out);
        let advanced = self
            .engine
            .advance(&mut |chunk| Self::observe(health, out, chunk));
        match advanced {
            Advance::Nothing => {}
            Advance::Stepped => self.handle_reset(),
            Advance::Finished(result) => self.finish_job(result.map_err(Into::into)),
            Advance::Booted { cache } => {
                let saved = match cache {
                    Some((path, data)) => data
                        .map_err(RpcError::from)
                        .and_then(|data| write_snapshot(&path, &data)),
                    None => Ok(None),
                };
                self.finish_job(saved.map(|cache| json!({"booted": true, "cache_saved": cache})));
            }
            Advance::Faulted(error) => {
                self.finish_job(Err(RpcError::new(code::GUEST_FAULT, error)));
                self.engine.pause_run();
            }
            Advance::CardError(error) => {
                self.finish_job(Err(RpcError::io(format!("card image read: {error}"))));
                self.engine.pause_run();
            }
        }
    }
}

#[cfg(all(test, feature = "sharc"))]
mod tests;
