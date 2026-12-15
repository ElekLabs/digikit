//! The block clock (`dk_time_blocks`, <dk/core/time.h>) in milliseconds: the one conversion the services share.

/// The block clock's rate (<dk/core/time.h> `DK_BLOCKS_PER_SECOND`).
pub const BLOCKS_PER_SECOND: u32 = 1500;

/// Milliseconds of `blocks` block-clock counts (1500 a second: 2 ms for 3 blocks, the fraction dropped). A reading wraps with the counter after about 33 days, so convert the
/// difference of two readings (`wrapping_sub`), not two converted readings.
pub const fn blocks_to_ms(blocks: u32) -> u32 {
    blocks / 3 * 2
}

#[cfg(test)]
mod tests;
