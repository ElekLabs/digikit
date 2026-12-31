//! [`DeviceKnobs`]: what the service reads of a device file.
mod tables;

use dkrt_svc_device_knobs::KnobFacts;

pub struct DeviceKnobs {
    pub device: u32,
    pub facts: KnobFacts,
    /// The firmware's pointer to the live kit, where its Sound objects lie, and the byte of a sound that holds its filter type; all 0 on a device without an
    /// owner per filter type.
    pub kit_ptr: u32,
    pub sound_off: u32,
    pub sound_stride: u32,
    pub filter_type_off: u32,
}

impl DeviceKnobs {
    /// The entry of the device `id`.
    pub fn of(id: u32) -> Option<&'static DeviceKnobs> {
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
