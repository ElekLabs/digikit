//! The period of the timer for a rate, with a small random variation so that the samples do not lock to the 10 ms tick.

/// Samples a second, within the limits.
pub const RATE_MIN: u16 = 100;
pub const RATE_MAX: u16 = 4000;

/// The timer counts at the bus clock of 132 MHz through the prescaler 2^[`PRESCALE`].
pub const PRESCALE: u16 = 5;
const COUNTS_PER_SECOND: u32 = 132_000_000 >> PRESCALE;

/// The modulus register values of a rate: `base + (random & mask)`. The timer counts `modulus + 1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Period {
    pub base: u16,
    pub mask: u16,
}

impl Period {
    /// `None` outside [`RATE_MIN`] to [`RATE_MAX`].
    pub fn of(rate: u16) -> Option<Self> {
        if !(RATE_MIN..=RATE_MAX).contains(&rate) {
            return None;
        }
        let counts = COUNTS_PER_SECOND / u32::from(rate);
        // the largest 2^n - 1 at or below an eighth of the period: the mean stays the period
        let span = 1u32 << (31 - (counts / 8).leading_zeros());
        Some(Self {
            base: (counts - 1 - span / 2) as u16,
            mask: (span - 1) as u16,
        })
    }

    /// The modulus for the random word `random`.
    #[inline(always)]
    pub fn modulus(self, random: u32) -> u16 {
        self.base + (random as u16 & self.mask)
    }
}

/// The next word of a 32-bit xorshift generator. A zero state is replaced.
#[inline(always)]
pub fn next_random(state: u32) -> u32 {
    let mut x = if state == 0 { 0x2545_f491 } else { state };
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    x
}

#[cfg(test)]
mod tests;
