use super::TrigLook;

/// The value the grid's step loop gives a trig that plays (layer 2, finding 205 section 1).
const PLAIN: u32 = 0x11;
/// The value of a programmed trig the track's mask rests now: the one place to change the look on this device.
const RESTED: u32 = 0x1a;

/// The trig-key look of `dn2`.
pub struct Dn2TrigLook;

impl TrigLook for Dn2TrigLook {
    fn plain() -> u32 {
        PLAIN
    }
    fn rested() -> u32 {
        RESTED
    }
}
