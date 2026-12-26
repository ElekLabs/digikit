//! The run loop's decisions: when the guest advances and what one pass does to it (inputs due, job checks, one chunk of emulated time).
//! The plumbing owns the command channel and the replies; the engine says how long it may wait for a command and what a pass found.

use std::time::Duration;

use super::*;

/// How the plumbing waits for the next command before it advances the guest again.
pub enum Wait {
    /// Take a command if one is waiting; otherwise advance the guest by one chunk.
    Poll,
    /// Wait up to this long for a command; on timeout, go round again without advancing.
    Timeout(Duration),
    /// Wait for a command as long as it takes: nothing advances.
    Block,
}

/// What one pass of the run loop did.
pub enum Advance {
    /// Nothing ran (no runtime).
    Nothing,
    /// A chunk of emulated time ran.
    Stepped,
    /// The job is over: finish it with this result.
    Finished(EngineResult),
    /// A cold boot reached ready: write its cache snapshot (when it asked for one) and finish the job with `{booted: true}`.
    Booted {
        cache: Option<(PathBuf, EngineResult<Vec<u8>>)>,
    },
    /// The guest faulted: finish the job with this error, then pause the run.
    Faulted(String),
    /// The card image could not be read: finish the job with this error, then pause the run.
    CardError(String),
}

impl Engine {
    /// How long the run loop may wait for a command. `carding`: a card or a patched MAIN boots on its worker thread, so the running
    /// guest waits. `store_pending`: the host has a card write waiting for its quiet period and wants to wake up for it.
    pub fn wait_for(&mut self, carding: bool, store_pending: bool) -> Wait {
        if self.wants_chunk(carding) {
            if self.free_run_ahead() {
                // Free running with the audio queue at its target, or (no audio) ahead of the wall clock: wait for a command
                // instead of stepping.
                Wait::Timeout(Duration::from_millis(1))
            } else {
                Wait::Poll
            }
        } else if carding {
            Wait::Timeout(Duration::from_millis(50))
        } else if store_pending {
            Wait::Timeout(Duration::from_millis(100))
        } else {
            Wait::Block
        }
    }

    /// One pass when no command is waiting: inputs that fell due land, the job is checked, and one chunk of emulated time runs.
    pub fn advance(&mut self, observe: &mut dyn FnMut(&Chunk)) -> Advance {
        if let Err(error) = self.fire_due() {
            return Advance::Finished(Err(error));
        }
        match self.job_progress() {
            Some(JobProgress::Done(result)) => return Advance::Finished(result),
            // The snapshot is taken: the press comes before the load is answered, so the host's first input finds it made.
            Some(JobProgress::Booted { cache }) => {
                return match self.press_auto_no() {
                    Ok(()) => Advance::Booted { cache },
                    Err(error) => Advance::Finished(Err(error)),
                };
            }
            #[cfg(feature = "sharc")]
            Some(JobProgress::Checkpoint(state)) => {
                return Advance::Finished(self.publish_checkpoint(*state));
            }
            None => {}
        }
        let patch_booting = self.patch_booting();
        match self.step_chunk(patch_booting, observe) {
            Stepped::Nothing => return Advance::Nothing,
            Stepped::Faulted(error) => return Advance::Faulted(error),
            Stepped::Stepped => {}
        }
        match self.card_error() {
            Some(error) => Advance::CardError(error),
            None => Advance::Stepped,
        }
    }
}
