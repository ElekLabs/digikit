//! The state of a `checkpoint` job: the quiet-point test and the bounds of the wait.

/// DSP frames link port 0 stays unchanged before the save (the cold boot's `QUIET_FRAMES`).
pub(crate) const QUIET_FRAMES: u64 = 400;
/// The link-quiet test: port 0 has nothing pending and has not changed for `QUIET_FRAMES` frames.
#[derive(Debug, Default)]
#[cfg_attr(not(feature = "sharc"), allow(dead_code))]
pub(crate) struct Quiet {
    last: Option<(u64, u32)>,
    changed_at: u64,
}

#[cfg_attr(not(feature = "sharc"), allow(dead_code))]
impl Quiet {
    /// Observe the link after a chunk; true when it has been quiet long enough.
    pub(crate) fn observe(&mut self, lp0_units: u64, lp0_pending: u32, frames: u64) -> bool {
        let now = (lp0_units, lp0_pending);
        if self.last != Some(now) {
            self.last = Some(now);
            self.changed_at = frames;
        }
        lp0_pending == 0 && frames >= self.changed_at + QUIET_FRAMES
    }
}

#[cfg_attr(not(feature = "sharc"), allow(dead_code))]
pub(crate) struct CheckpointJob {
    pub(super) quiet: Quiet,
    pub(super) end_icount: u64,
    pub(super) started_icount: u64,
    /// Why the last chunk was not a quiet point, for the timeout error.
    pub(super) waiting_on: &'static str,
}

impl CheckpointJob {
    /// The instructions the next chunk may run.
    pub(crate) fn budget(&self, icount: u64) -> u64 {
        self.end_icount.saturating_sub(icount).max(1)
    }
}

#[cfg(test)]
mod tests;
