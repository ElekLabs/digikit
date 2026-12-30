//! `TrigLook`: the LED values of the trig keys that differ between devices (finding 205 section 1).
//!
//! The service file gives the two values of its device (`TRIG_LOOK` of `dks/src/device_profile.rs`); the code that uses them is the same on every device.

#[derive(Clone, Copy)]
pub struct TrigLook {
    plain: u32,
    rested: u32,
}

impl TrigLook {
    pub const fn new(plain: u32, rested: u32) -> TrigLook {
        TrigLook { plain, rested }
    }

    /// The value (the LED setter's last argument) the grid's step loop gives a programmed trig that plays, in the layer of the trig keys. The device's firmware chooses it.
    pub const fn plain(self) -> u32 {
        self.plain
    }

    /// The value shown for a programmed trig the track's step mask rests in the pass playing now: a look chosen for the device, never the playing, muted or edited values of the grid.
    pub const fn rested(self) -> u32 {
        self.rested
    }
}
