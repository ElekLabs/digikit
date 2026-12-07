//! Stepping jobs: start, progress, cancel and finish, and the `step`, `run_until` and run-mode requests that start them.

use super::*;

impl Controller {
    /// Whether the active job is finished before another chunk.
    pub(super) fn job_progress(&mut self) -> Option<RpcResult> {
        match self.engine.job_progress()? {
            JobProgress::Done(result) => Some(result.map_err(Into::into)),
            JobProgress::Booted { cache } => {
                let saved = match cache {
                    Some((path, data)) => data
                        .map_err(RpcError::from)
                        .and_then(|data| write_snapshot(&path, &data)),
                    None => Ok(None),
                };
                Some(saved.map(|cache| json!({"booted": true, "cache_saved": cache})))
            }
            #[cfg(feature = "sharc")]
            JobProgress::Checkpoint(state) => Some(self.checkpoint_publish(*state)),
        }
    }

    pub(super) fn finish_job(&mut self, result: RpcResult) {
        let Some(done) = self.engine.finish_job(result.map_err(Into::into)) else {
            return;
        };
        self.answer(done);
    }

    /// Answer the request a finished job belongs to.
    fn answer(&mut self, done: JobDone) {
        let Some(reply) = self.replies.remove(&done.ticket) else {
            return;
        };
        let result = done
            .result
            .map(|value| self.envelope(value))
            .map_err(|error| {
                let mut error = RpcError::from(error);
                let status = self.envelope(json!({}));
                error.data = Some(error.data.take().unwrap_or(status));
                error
            });
        let _ = reply.send(result);
    }

    /// Drop the active job without an answer: its runtime is gone, and the request hears the reply channel close.
    pub(super) fn drop_job(&mut self) {
        if let Some(ticket) = self.engine.drop_job() {
            self.replies.remove(&ticket);
        }
    }

    /// Start a job on the engine for the request that waits on `reply`.
    pub(super) fn start_job(
        &mut self,
        reply: &RpcReply,
        start: impl FnOnce(&mut Engine) -> engine::EngineResult<Ticket>,
    ) -> Result<(), RpcError> {
        if self.engine.job_running() {
            return Err(self.busy(""));
        }
        let ticket = start(&mut self.engine)?;
        self.replies.insert(ticket, reply.clone());
        Ok(())
    }

    pub(super) fn rpc_run_mode(&mut self, p: &Params) -> RpcResult {
        let mode = p.str("mode")?;
        let mode =
            Mode::parse(mode).ok_or_else(|| RpcError::bad_params("mode is ui, free or paused"))?;
        let previous = self.engine.set_mode(mode);
        Ok(json!({"previous": previous.name()}))
    }

    pub(super) fn rpc_step(
        &mut self,
        p: &Params,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        let n = p.u64("instructions")?;
        if !self.engine.has_runtime() {
            return no_firmware();
        }
        if n == 0 {
            return Ok(Some(json!({"stepped": 0})));
        }
        let wall = p.opt_f64("timeout_wall_s")?;
        self.start_job(reply, |engine| engine.start_steps(n, wall))?;
        Ok(None)
    }

    pub(super) fn rpc_run_until(
        &mut self,
        p: &Params,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        if !self.engine.has_runtime() {
            return no_firmware();
        }
        let until = if let Some(n) = p.opt_u64("elapsed")? {
            Until::Elapsed(n)
        } else if let Some(n) = p.opt_u64("icount")? {
            Until::Icount(n)
        } else if let Some(n) = p.opt_u64("frames")? {
            Until::Frames(n)
        } else if let Some(s) = p.opt_f64("audio_s")? {
            Until::Frames((s * scenario::FRAMES_PER_SECOND).round() as u64)
        } else {
            return Err(RpcError::bad_params(
                "run_until needs one of elapsed, icount, frames, audio_s",
            ));
        };
        self.engine.until_supported(&until)?;
        let wall = p.opt_f64("timeout_wall_s")?;
        self.start_job(reply, |engine| engine.start_until(until, wall))?;
        Ok(None)
    }

    /// Cancel the long job that runs (`job.cancel`): a cold boot (its worker stops at the next chunk and the load answers
    /// CANCELLED), a card load, or a stepping job. Returns the kind cancelled, or None.
    pub(super) fn cancel_job(&mut self) -> Option<&'static str> {
        // The job stays until `poll_patch` takes the worker's result.
        if self.engine.cancel_patch() {
            return Some("boot");
        }
        if self.card_job.is_some() {
            self.cancel_card();
            return Some("card");
        }
        let label = self.engine.job_label()?;
        self.finish_job(Err(RpcError::new(code::CANCELLED, "cancelled")));
        Some(label)
    }
}

#[cfg(test)]
mod tests;
