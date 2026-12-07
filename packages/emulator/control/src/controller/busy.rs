//! The refusal for a request that arrives while a job runs: it names the job and how long it has run.

use super::*;
use crate::engine::ErrorKind;

impl Controller {
    /// The BUSY error for the running job. `before` is what the caller was about to do ("loading firmware"); empty
    /// when the request has no such phrase.
    pub(super) fn busy(&self, before: &str) -> RpcError {
        busy_error(&self.engine, self.card_job.as_ref(), before).into()
    }
}

/// The BUSY refusal for the running job: a boot, else a card load, else a stepping job.
pub(super) fn busy_error(engine: &Engine, card_job: Option<&CardJob>, before: &str) -> EngineError {
    let job = if let Some(j) = engine.patch_status() {
        Some(("boot", j.elapsed))
    } else if let Some(j) = card_job {
        Some(("card load", j.build.elapsed()))
    } else {
        engine.job_info()
    };
    EngineError::new(ErrorKind::Busy, busy_message(job, before))
}

/// `a job is running (<name>, <n> s so far)`, then `; wait for it before <before>` when `before` is not empty.
fn busy_message(job: Option<(&str, f64)>, before: &str) -> String {
    let (name, seconds) = job.unwrap_or(("unknown", 0.0));
    let wait = if before.is_empty() {
        String::new()
    } else {
        format!("; wait for it before {before}")
    };
    format!("a job is running ({name}, {seconds:.0} s so far){wait}")
}

#[cfg(test)]
mod tests;
