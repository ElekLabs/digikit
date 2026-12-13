//! The peer restart hook: a test makes the peer CPU restart the way the stock firmware's upload does (the window test pattern, the stock fill, the new program), and the
//! program's own start waits for an upload delay. The gate is MAIN ticks (instructions), like every other deadline of the peer model.

/// Holds the peer program back until its start tick.
#[derive(Default)]
pub(crate) struct PeerRestart {
    start_at: Option<u64>,
}

impl PeerRestart {
    /// The program may start `delay` ticks after `now`.
    pub(crate) fn arm(&mut self, now: u64, delay: u64) {
        self.start_at = Some(now.saturating_add(delay));
    }

    /// Whether the start still waits at `now`.
    pub(crate) fn holds(&self, now: u64) -> bool {
        self.start_at.is_some_and(|at| now < at)
    }

    /// The program starts: the gate opens.
    pub(crate) fn release(&mut self) {
        self.start_at = None;
    }
}

#[cfg(test)]
mod tests {
    use super::PeerRestart;

    #[test]
    fn a_restart_holds_the_start_for_its_delay_and_releases_once() {
        let mut gate = PeerRestart::default();
        assert!(!gate.holds(0), "an unarmed gate holds nothing");
        gate.arm(1_000, 500);
        assert!(gate.holds(1_499));
        assert!(!gate.holds(1_500));
        gate.release();
        assert!(!gate.holds(0), "released");
    }

    #[test]
    fn a_zero_delay_starts_at_the_next_slice() {
        let mut gate = PeerRestart::default();
        gate.arm(10, 0);
        assert!(!gate.holds(10));
    }
}
