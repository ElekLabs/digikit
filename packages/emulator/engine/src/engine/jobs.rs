//! Stepping jobs: start, progress and finish.

use super::*;

/// What a job's check before a chunk found.
pub enum JobProgress {
    /// The job is over: the plumbing finishes it with this result.
    Done(EngineResult),
    /// A cold boot reached ready. `cache` is the snapshot of the ready state for the path the boot was asked to cache to; the plumbing
    /// writes it and finishes the job with the report.
    Booted {
        cache: Option<(PathBuf, EngineResult<Vec<u8>>)>,
    },
    /// A checkpoint reached its quiet point: the plumbing publishes this state and finishes the job with the report.
    #[cfg(feature = "sharc")]
    Checkpoint(Box<CheckpointState>),
}

impl Engine {
    /// A ticket for work the plumbing will match to its request.
    pub fn mint_ticket(&mut self) -> Ticket {
        self.next_ticket += 1;
        Ticket(self.next_ticket)
    }

    /// Start a job. The caller has checked that no job runs.
    pub(super) fn start_job(
        &mut self,
        kind: JobKind,
        wall_limit: Option<f64>,
        partial: Value,
        label: &'static str,
    ) -> Ticket {
        let ticket = self.mint_ticket();
        self.job = Some(Job {
            kind,
            ticket,
            flash_boot: None,
            started: Instant::now(),
            wall_limit,
            partial,
            label,
        });
        ticket
    }

    /// `step`: run `n` more instructions. A job already running is refused.
    pub fn start_steps(&mut self, n: u64, wall_limit: Option<f64>) -> EngineResult<Ticket> {
        let icount = self.icount().ok_or_else(EngineError::no_firmware)?;
        self.refuse_when_running()?;
        Ok(self.start_job(
            JobKind::Steps { end: icount + n },
            wall_limit,
            json!({"requested": n}),
            "step",
        ))
    }

    /// `run_until`: run to `until`. A job already running is refused.
    pub fn start_until(&mut self, until: Until, wall_limit: Option<f64>) -> EngineResult<Ticket> {
        self.refuse_when_running()?;
        Ok(self.start_job(JobKind::Until(until), wall_limit, json!({}), "run_until"))
    }

    /// `mem.cf.sample`: read the longwords at `addrs` `count` times, `every` base-rate instructions apart, the first read now. A job
    /// already running is refused.
    pub fn start_sampling(
        &mut self,
        addrs: Vec<u32>,
        every: u64,
        count: u64,
        wall_limit: Option<f64>,
    ) -> EngineResult<Ticket> {
        let start = self
            .runtime
            .as_ref()
            .ok_or_else(EngineError::no_firmware)?
            .elapsed_emulated();
        self.refuse_when_running()?;
        let sampler = Sampler::new(addrs, every, count, start).map_err(EngineError::bad_params)?;
        Ok(self.start_job(
            JobKind::Sample(sampler),
            wall_limit,
            json!({}),
            "mem.cf.sample",
        ))
    }

    fn refuse_when_running(&self) -> EngineResult<()> {
        match self.job_info() {
            Some((label, seconds)) => Err(EngineError::new(
                ErrorKind::Busy,
                format!("a job is running ({label}, {seconds:.0} s so far)"),
            )),
            None => Ok(()),
        }
    }

    /// Whether the active job is finished before another chunk.
    pub fn job_progress(&mut self) -> Option<JobProgress> {
        let job = self.job.as_ref()?;
        if matches!(job.kind, JobKind::Checkpoint(_)) {
            #[cfg(feature = "sharc")]
            return self.checkpoint_progress();
            #[cfg(not(feature = "sharc"))]
            return None;
        }
        let runtime = self.runtime.as_mut()?;
        let icount = runtime.icount();
        if let Some(limit) = job.wall_limit
            && job.started.elapsed().as_secs_f64() > limit
        {
            return Some(JobProgress::Done(Err(EngineError::new(
                ErrorKind::Timeout,
                "wall-clock timeout",
            ))));
        }
        if let Some(JobKind::Sample(_)) = self.job.as_ref().map(|j| &j.kind) {
            return self.sample_progress();
        }
        let done = |reached: bool| reached.then(|| JobProgress::Done(Ok(json!({}))));
        match &job.kind {
            JobKind::Steps { end } => done(icount >= *end),
            JobKind::Until(Until::Elapsed(n)) => done(runtime.elapsed_emulated() >= *n),
            JobKind::Until(Until::Icount(n)) => done(icount >= *n),
            JobKind::Until(Until::Frames(n)) => done(frames(runtime) >= *n),
            JobKind::Sample(_) | JobKind::Checkpoint(_) => None,
            JobKind::Boot { cache, limit, .. } => {
                if runtime.status().ready {
                    self.boot_resets = 0;
                    // The boot cache is an optimisation. A snapshot does not carry a running second CPU (`save_state`), so a device with
                    // one boots cold every time; an explicit `state.save` still reports it.
                    let cache = match cache {
                        Some(path) if runtime.peer_cpu().is_none() => Some((
                            path.clone(),
                            runtime.save_state().map_err(|e| {
                                EngineError::new(ErrorKind::GuestFault, format!("snapshot: {e}"))
                            }),
                        )),
                        _ => None,
                    };
                    runtime.rebase_clock();
                    Some(JobProgress::Booted { cache })
                } else if icount >= *limit {
                    Some(JobProgress::Done(Err(EngineError::new(
                        ErrorKind::Timeout,
                        format!("not ready after {limit} instructions"),
                    ))))
                } else {
                    None
                }
            }
        }
    }

    /// A sampling job: take the read that is due, and finish with the series after the last one.
    fn sample_progress(&mut self) -> Option<JobProgress> {
        let runtime = self.runtime.as_mut()?;
        let elapsed = runtime.elapsed_emulated();
        let Some(JobKind::Sample(sampler)) = self.job.as_mut().map(|j| &mut j.kind) else {
            return None;
        };
        if sampler.due(elapsed) {
            let values = sampler.addrs().iter().map(|a| runtime.peek32(*a)).collect();
            sampler.take(elapsed, values);
        }
        sampler
            .done()
            .then(|| JobProgress::Done(Ok(sampler.result())))
    }

    /// End the active job with `result`: merge the report the load started with, install its flash receipt and report that a firmware
    /// load finished. The plumbing answers the request of the returned ticket.
    pub fn finish_job(&mut self, result: EngineResult) -> Option<JobDone> {
        let job = self.job.take()?;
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
            value
        });
        if result.is_ok() {
            self.install_flash_boot(job.flash_boot);
        }
        if label == "firmware.load" {
            self.emit(EngineEvent::FirmwareLoaded {
                ok: result.is_ok(),
                seconds,
            });
        }
        Some(JobDone {
            ticket: job.ticket,
            result,
        })
    }

    /// Drop the active job without an answer (its runtime is gone); its ticket.
    pub fn drop_job(&mut self) -> Option<Ticket> {
        self.job.take().map(|job| job.ticket)
    }
}
