//! `TrigLook`: the LED values of the trig keys that differ between devices (finding 205 section 1).
//!
//! They are facts of each device (`[sequencer.trig_led]` of `devices/*.toml`), written into `tables.rs` by `patchkit gen`; the code that uses them is the same on every device.
mod tables;

#[derive(Clone, Copy)]
pub struct TrigLook {
    device: u32,
    plain: u32,
    rested: u32,
}

impl TrigLook {
    /// The look of the device with id `device`. For a constant: a device whose file gives no look does not compile there.
    pub const fn of(device: u32) -> TrigLook {
        let mut i = 0;
        while i < tables::DEVICES.len() {
            if tables::DEVICES[i].device == device {
                return tables::DEVICES[i];
            }
            i += 1;
        }
        panic!("no trig look for this device")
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
