//! The refusal for a request that arrives while a job runs: it names the job and how long it has run.

use super::*;

impl Controller {
    /// The BUSY error for the running job. `before` is what the caller was about to do ("loading firmware"); empty
    /// when the request has no such phrase.
    pub(super) fn busy(&self, before: &str) -> RpcError {
        RpcError::new(code::BUSY, busy_message(self.running_job(), before))
    }

    /// The running job as `(name, seconds run)`: a boot, else a card load, else a stepping job.
    fn running_job(&self) -> Option<(&'static str, f64)> {
        if let Some(j) = &self.patch_job {
            Some(("boot", j.started.elapsed().as_secs_f64()))
        } else if let Some(j) = &self.card_job {
            Some(("card load", j.started.elapsed().as_secs_f64()))
        } else {
            self.engine
                .job
                .as_ref()
                .map(|j| (j.label, j.started.elapsed().as_secs_f64()))
        }
    }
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
