/// Turns the readings of the block clock into elapsed milliseconds: the owner of the last reading and of the part of a millisecond not yet passed on. The one conversion, so no
/// module converts. Milliseconds are 1000 a second and blocks 1500, so a block is two thirds of a millisecond: the clock counts in thirds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockClock {
    last: Option<u32>,
    /// The thirds of a millisecond not yet passed on (0 to 2).
    thirds: u32,
}

impl BlockClock {
    pub const fn new() -> BlockClock {
        BlockClock {
            last: None,
            thirds: 0,
        }
    }

    /// The milliseconds passed since the last reading `now` (a wrapping block count: the difference is taken as unsigned). The first reading only starts the clock.
    pub fn advance(&mut self, now: u32) -> u32 {
        let elapsed = match self.last {
            Some(last) => now.wrapping_sub(last),
            None => 0,
        };
        self.last = Some(now);
        // a wrapped reading cannot be told from a long pause: both pass as one long pause, which only ends a peek
        let thirds = u64::from(elapsed) * 2 + u64::from(self.thirds);
        self.thirds = (thirds % 3) as u32;
        (thirds / 3) as u32
    }
}

impl Default for BlockClock {
    fn default() -> BlockClock {
        BlockClock::new()
    }
}

#[cfg(test)]
mod tests;
