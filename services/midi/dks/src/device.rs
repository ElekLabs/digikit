//! [`DevicePanel`]: what LEARN reads of a device file: the key ids of encoder A's push (B to H follow) and of NO, and the LED id of NO.
mod tables;

pub struct DevicePanel {
    pub device: u32,
    pub first_push: u32,
    pub no_key: u32,
    /// 0: no LED of NO is known.
    pub no_led: u32,
    /// The cached DDR window: a word outside it is never read.
    pub ddr_base: u32,
    pub ddr_bytes: u32,
}

impl DevicePanel {
    /// The entry of the device `id`.
    #[inline(never)]
    pub fn of(id: u32) -> Option<&'static DevicePanel> {
        // a loop, not an iterator: the search over a few rows costs the image a tenth of it
        let mut i = 0;
        while i < tables::DEVICES.len() {
            if tables::DEVICES[i].device == id {
                return Some(&tables::DEVICES[i]);
            }
            i += 1;
        }
        None
    }
}
