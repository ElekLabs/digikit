//! Whether the DSP lives: the one rule set that turns heartbeat readings and the block clock into "stopped", "running again" and "hung".
//!
//! One reading, whichever pass it comes from (the poll a second or a sampling pass after the stop), is judged by the same rule. The heartbeat cannot run faster
//! than the block clock, so a reading that jumps further than the clock allows is garbled and never becomes the reference.
use super::beat::Beat;
use super::deadline::Deadline;

/// The heartbeat must have moved within this many blocks (3 s) of the block counter's advance; a heartbeat that never moved gets 20 s.
const STALL_BLOCKS: u32 = 4500;
const NEVER_BLOCKS: u32 = 30000;
/// A stopped DSP leaves its two reply records one block apart (finding 47, rung C), so after a stop only a beat this many blocks past the larger one counts as
/// running again. The same blocks of slack are allowed to a beat over the clock (the two clocks are read a few blocks apart).
const RESUME_MARGIN: u32 = 16;
/// A DSP that stays stopped this long (blocks, 1 s) is hung: a reset is due. A DSP that resumes inside it is not reset.
const GRACE_BLOCKS: u32 = 1500;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// No forward beat yet.
    Starting,
    Running,
    /// Stopped at block `since`; the hang is not reported yet.
    Stalled {
        since: u32,
    },
    /// The hang was reported (and acted on or withheld): the stop stays, until the DSP runs again.
    Faulted,
}

/// What a reading decided.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Verdict {
    Quiet,
    /// The DSP stopped; its last beat, if it ever had one.
    Stopped(Option<Beat>),
    /// The DSP runs again, at this beat.
    Resumed(Beat),
    /// The stop has lasted the grace period: a reset is due (reported once).
    Hang,
}

pub(crate) struct Liveness {
    state: State,
    /// The reference beat: the newest that counted, and the block it was read at. After a stop, the larger of the two records.
    last: Option<Beat>,
    last_at: u32,
}

impl Liveness {
    pub(crate) const fn new() -> Self {
        Liveness {
            state: State::Starting,
            last: None,
            last_at: 0,
        }
    }

    /// The watch begins at block `now`: the wait for a first beat counts from here.
    pub(crate) fn begin(&mut self, now: u32) {
        *self = Liveness {
            state: State::Starting,
            last: None,
            last_at: now,
        };
    }

    /// Has the DSP been called stopped, and not yet seen running again?
    pub(crate) fn is_stopped(&self) -> bool {
        matches!(self.state, State::Stalled { .. } | State::Faulted)
    }

    /// The newest beat that counted.
    pub(crate) fn last(&self) -> Option<Beat> {
        self.last
    }

    /// One reading at block `now`: the beat of the reply, or `None` when the DSP sent no reply at all (a cleared record, or one a stopped DSP never finished).
    /// A reading that moved the beat on counts as progress. One that did not counts toward the stall; so does a missing reply, but only once the DSP was seen
    /// running (before that, a DSP that sends nothing is not called stopped).
    pub(crate) fn observe(&mut self, beat: Option<Beat>, now: u32) -> Verdict {
        if let Some(b) = beat {
            let verdict = self.take(b, now);
            if verdict != Verdict::Quiet {
                return verdict;
            }
        }
        let counts = beat.is_some() || self.state == State::Running;
        self.judge(now, counts)
    }

    /// A reply that says nothing about the beat (its header is wrong): only the clock moves. It is no stall, and the hang can still fall due.
    pub(crate) fn elapse(&mut self, now: u32) -> Verdict {
        self.judge(now, false)
    }

    /// A beat: does it count, and does it end a stop?
    fn take(&mut self, b: Beat, now: u32) -> Verdict {
        let Some(reference) = self.last else {
            self.last = Some(b);
            self.last_at = now;
            return Verdict::Quiet;
        };
        let ahead = b.advance_since(reference);
        let allowed = now.wrapping_sub(self.last_at).saturating_add(RESUME_MARGIN);
        // a backward beat is the older record of a stopped DSP or a restart, and a beat further than the clock allows is garbled: neither is progress
        if ahead <= 0 || ahead as u32 > allowed {
            return Verdict::Quiet;
        }
        let stopped = self.is_stopped();
        if stopped && ahead as u32 <= RESUME_MARGIN {
            // the other record of a stopped DSP: the larger value is the reference
            self.last = Some(b);
            self.last_at = now;
            return Verdict::Quiet;
        }
        self.last = Some(b);
        self.last_at = now;
        self.state = State::Running;
        if stopped {
            Verdict::Resumed(b)
        } else {
            Verdict::Quiet
        }
    }

    /// No progress in this reading: has the time come to call it stopped (when the reading `counts` toward that), or hung?
    fn judge(&mut self, now: u32, counts: bool) -> Verdict {
        let still = now.wrapping_sub(self.last_at);
        // an if chain, not a `match`: a dense match becomes a PC-relative jump table, which is not ColdFire code
        if counts
            && (self.state == State::Starting && still >= NEVER_BLOCKS
                || self.state == State::Running && still >= STALL_BLOCKS)
        {
            self.state = State::Stalled { since: now };
            return Verdict::Stopped(self.last);
        }
        if let State::Stalled { since } = self.state {
            // only after a valid beat was ever read (a DSP that has not started leaves no diagnostic block); whatever replies come, or none
            if self.last.is_some() && Deadline::after(since, GRACE_BLOCKS).is_due(now) {
                self.state = State::Faulted;
                return Verdict::Hang;
            }
        }
        Verdict::Quiet
    }
}

#[cfg(test)]
mod tests;
