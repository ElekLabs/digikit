use super::TrigLook;

/// The value the grid's step loop gives a trig that plays (layer 2, finding 205 section 1).
const PLAIN: u32 = 3;
/// The value of a programmed trig the track's mask rests now: the one place to change the look on this device.
const RESTED: u32 = 4;

/// The trig-key look of `st`.
pub struct StTrigLook;

impl TrigLook for StTrigLook {
    fn plain() -> u32 {
        PLAIN
    }
    fn rested() -> u32 {
        RESTED
    }
}
