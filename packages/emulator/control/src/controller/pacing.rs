//! Pacing of a free-running runtime against the wall clock.

/// How far a paced runtime may lag the wall clock before its stretch starts again, in seconds.
pub(super) const PACE_SLACK_S: f64 = 0.05;

/// Pacing of a free-running runtime without audio: after `wall_s` seconds of wall clock a runtime that executed `executed` instructions
/// (`None`: its count went back) is ahead of the clock (`Some(true)`: wait), on time or a little behind (`Some(false)`: step), or
/// lagging by more than the slack (`None`: start the stretch again).
pub(super) fn pace_ahead(wall_s: f64, executed: Option<u64>, ips: u64) -> Option<bool> {
    let seconds = executed? as f64 / ips as f64;
    if seconds + PACE_SLACK_S < wall_s {
        None
    } else {
        Some(seconds > wall_s)
    }
}

#[cfg(test)]
mod tests;
