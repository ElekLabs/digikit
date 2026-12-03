//! Pacing of a free-running runtime against the wall clock.

use super::*;

/// How far a paced runtime may lag the wall clock before its stretch starts again, in seconds.
const PACE_SLACK_S: f64 = 0.05;

/// Pacing of a free-running runtime without audio: after `wall_s` seconds of wall clock a runtime that executed `executed` instructions
/// (`None`: its count went back) is ahead of the clock (`Some(true)`: wait), on time or a little behind (`Some(false)`: step), or
/// lagging by more than the slack (`None`: start the stretch again).
fn pace_ahead(wall_s: f64, executed: Option<u64>, ips: u64) -> Option<bool> {
    let seconds = executed? as f64 / ips as f64;
    if seconds + PACE_SLACK_S < wall_s {
        None
    } else {
        Some(seconds > wall_s)
    }
}

impl Controller {
    /// Whether a free-running runtime without DSP audio is ahead of the wall clock (`Config::pace_free`). The paced stretch starts at the
    /// first check and again after any pause, job or clock rebase; a stretch that fell more than `PACE_SLACK_S` behind (a slow host, a
    /// long command) starts again instead of catching up in a burst.
    pub(super) fn must_wait_for_clock(&mut self) -> bool {
        let paced = self.pace_free
            && self.mode == Mode::Free
            && self.job.is_none()
            && self.runtime.as_ref().is_some_and(|r| !r.has_audio());
        let (elapsed, ips) = match self.runtime.as_ref() {
            Some(r) if paced => (r.elapsed_instructions(), r.cf_ips()),
            _ => {
                self.pace_anchor = None;
                return false;
            }
        };
        let now = Instant::now();
        let (start, base) = *self.pace_anchor.get_or_insert((now, elapsed));
        match pace_ahead(
            now.duration_since(start).as_secs_f64(),
            elapsed.checked_sub(base),
            ips,
        ) {
            Some(ahead) => ahead,
            // the clock went back (rebased) or the stretch lags: start a new one
            None => {
                self.pace_anchor = Some((now, elapsed));
                false
            }
        }
    }
}

#[cfg(test)]
mod tests;
