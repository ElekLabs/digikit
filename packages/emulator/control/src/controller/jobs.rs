//! Stepping jobs: start, progress, cancel and finish, and the `step`, `run_until` and run-mode requests that start them.

use super::*;

impl Controller {
    /// Whether the active job is finished before another chunk.
    pub(super) fn job_progress(&mut self) -> Option<RpcResult> {
        let job = self.job.as_ref()?;
        if matches!(job.kind, JobKind::Checkpoint(_)) {
            return self.checkpoint_progress();
        }
        let runtime = self.runtime.as_mut()?;
        let icount = runtime.icount();
        if let Some(limit) = job.wall_limit
            && job.started.elapsed().as_secs_f64() > limit
        {
            return Some(Err(RpcError::new(code::TIMEOUT, "wall-clock timeout")));
        }
        match &job.kind {
            JobKind::Steps { end } => (icount >= *end).then(|| Ok(json!({}))),
            JobKind::Until(Until::Elapsed(n)) => {
                (runtime.elapsed_emulated() >= *n).then(|| Ok(json!({})))
            }
            JobKind::Until(Until::Icount(n)) => (icount >= *n).then(|| Ok(json!({}))),
            JobKind::Until(Until::Frames(n)) => (frames(runtime) >= *n).then(|| Ok(json!({}))),
            JobKind::Checkpoint(_) => None,
            JobKind::Boot { cache, limit } => {
                if runtime.status().ready {
                    self.boot_resets = 0;
                    // The boot cache is an optimisation. A snapshot does not carry a running second CPU (`save_state`), so a device with
                    // one boots cold every time; an explicit `state.save` still reports it.
                    let saved = match cache {
                        Some(path) if runtime.peer_cpu().is_none() => save_cache(runtime, path),
                        _ => Ok(None),
                    };
                    runtime.rebase_clock();
                    Some(saved.map(|cache| json!({"booted": true, "cache_saved": cache})))
                } else if icount >= *limit {
                    Some(Err(RpcError::new(
                        code::TIMEOUT,
                        format!("not ready after {limit} instructions"),
                    )))
                } else {
                    None
                }
            }
        }
    }

    pub(super) fn finish_job(&mut self, result: RpcResult) {
        let Some(job) = self.job.take() else {
            return;
        };
        let seconds = job.started.elapsed().as_secs_f64();
        let label = job.label;
        let result = result.map(|mut value| {
            if let (Value::Object(into), Value::Object(from)) = (&mut value, &job.partial) {
                for (key, v) in from {
                    into.entry(key.clone()).or_insert_with(|| v.clone());
                }
            }
            if value.get("seconds").is_none() || label == "firmware.load" {
                value["seconds"] = seconds.into();
            }
            self.envelope(value)
        });
        let result = result.map_err(|mut error| {
            let status = self.envelope(json!({}));
            error.data = Some(error.data.take().unwrap_or(status));
            error
        });
        if result.is_ok() {
            self.install_flash_boot(job.flash_boot);
        }
        if label == "firmware.load" {
            let ok = result.is_ok();
            self.emit("firmware.loaded", json!({"ok": ok, "seconds": seconds}));
        }
        let _ = job.reply.send(result);
    }

    pub(super) fn start_job(
        &mut self,
        kind: JobKind,
        reply: &RpcReply,
        wall_limit: Option<f64>,
        partial: Value,
        label: &'static str,
    ) -> Result<(), RpcError> {
        if self.job.is_some() {
            return Err(self.busy(""));
        }
        self.job = Some(Job {
            kind,
            flash_boot: None,
            reply: reply.clone(),
            started: Instant::now(),
            wall_limit,
            partial,
            label,
        });
        Ok(())
    }

    pub(super) fn rpc_run_mode(&mut self, p: &Params) -> RpcResult {
        let mode = p.str("mode")?;
        let mode =
            Mode::parse(mode).ok_or_else(|| RpcError::bad_params("mode is ui, free or paused"))?;
        let previous = std::mem::replace(&mut self.mode, mode);
        self.emit("mode", json!({"mode": mode.name()}));
        Ok(json!({"previous": previous.name()}))
    }

    pub(super) fn rpc_step(
        &mut self,
        p: &Params,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        let n = p.u64("instructions")?;
        let icount = self.with_runtime(|r| Ok(r.icount()))?;
        if n == 0 {
            return Ok(Some(json!({"stepped": 0})));
        }
        let wall = p.opt_f64("timeout_wall_s")?;
        self.start_job(
            JobKind::Steps { end: icount + n },
            reply,
            wall,
            json!({"requested": n}),
            "step",
        )?;
        Ok(None)
    }

    pub(super) fn rpc_run_until(
        &mut self,
        p: &Params,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        let (icount, elapsed) =
            self.with_runtime(|r| Ok((r.icount(), r.elapsed_instructions())))?;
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
        let _ = (icount, elapsed);
        if matches!(until, Until::Frames(_))
            && !self.runtime.as_ref().is_some_and(Runtime::has_audio)
        {
            return Err(RpcError::new(
                code::AUDIO_UNAVAILABLE,
                "frames and audio_s need a DSP audio session",
            ));
        }
        let wall = p.opt_f64("timeout_wall_s")?;
        self.start_job(JobKind::Until(until), reply, wall, json!({}), "run_until")?;
        Ok(None)
    }

    /// Cancel the long job that runs (`job.cancel`): a cold boot (its worker stops at the next chunk and the load answers
    /// CANCELLED), a card load, or a stepping job. Returns the kind cancelled, or None.
    pub(super) fn cancel_job(&mut self) -> Option<&'static str> {
        if let Some(j) = &self.patch_job {
            // The job stays until `poll_patch` takes the worker's result.
            j.cancel.store(true, Ordering::Relaxed);
            return Some("boot");
        }
        if self.card_job.is_some() {
            self.cancel_card();
            return Some("card");
        }
        if let Some(j) = &self.job {
            let label = j.label;
            self.finish_job(Err(RpcError::new(code::CANCELLED, "cancelled")));
            return Some(label);
        }
        None
    }
}

#[cfg(test)]
mod tests;
