//! The block clock (`dk_time_blocks`, <dk/core/time.h>) in milliseconds: the one conversion the services share.

/// The block clock's rate (<dk/core/time.h> `DK_BLOCKS_PER_SECOND`).
pub const BLOCKS_PER_SECOND: u32 = 1500;

/// Milliseconds of `blocks` block-clock counts (1500 a second: 2 ms for 3 blocks, the fraction dropped). A reading wraps with the counter after about 33 days, so convert the
/// difference of two readings (`wrapping_sub`), not two converted readings.
pub const fn blocks_to_ms(blocks: u32) -> u32 {
    blocks / 3 * 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_blocks_are_two_milliseconds() {
        assert_eq!(blocks_to_ms(BLOCKS_PER_SECOND), 1000);
        assert_eq!(blocks_to_ms(3), 2);
        assert_eq!(blocks_to_ms(2), 0);
    }

    #[test]
    fn the_difference_of_two_wrapping_readings_converts() {
        let (a, b) = (u32::MAX - 2, 147u32);
        assert_eq!(blocks_to_ms(b.wrapping_sub(a)), blocks_to_ms(150));
    }
}
