/// Milliseconds between two settle steps of the knob motions.
pub const SETTLE_PERIOD_MS: u32 = 100;

/// Turns elapsed time into due settle steps: the owner of the part of a period not yet used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettleClock {
    elapsed: u32,
}

impl SettleClock {
    pub const fn new() -> SettleClock {
        SettleClock { elapsed: 0 }
    }

    /// Add `elapsed_ms` (the difference of two wrapping clock readings, converted) and return how many whole 100 ms periods are due; the rest carries to the next call.
    pub fn advance(&mut self, elapsed_ms: u32) -> u32 {
        let total = self.elapsed.saturating_add(elapsed_ms);
        self.elapsed = total % SETTLE_PERIOD_MS;
        total / SETTLE_PERIOD_MS
    }
}

impl Default for SettleClock {
    fn default() -> SettleClock {
        SettleClock::new()
    }
}

#[cfg(test)]
mod tests;
