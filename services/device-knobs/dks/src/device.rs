//! [`DeviceFacts`]: what the service reads of a device file.
mod tables;

use dkrt_svc_device_knobs::KnobFacts;

pub struct DeviceFacts {
    pub device: u32,
    pub facts: KnobFacts,
    /// The byte of a sound's record that holds its filter type; 0 on a device without an owner per filter type.
    pub filter_type_off: u32,
    /// Where the first sound's record lies in a kit's record.
    pub sounds_off: u32,
}

impl DeviceFacts {
    /// The entry of the device `id`.
    pub fn of(id: u32) -> Option<&'static DeviceFacts> {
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
