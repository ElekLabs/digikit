//! Which tracks can hold one of our machines, so that our code may write to them: every track of the Digitakt II and the Digitone II, the 8 digital tracks of the
//! Syntakt (the other 4 are analog and nothing of ours writes to them). The count of each device is in the service's device table (`service_device`).
use crate::device::service_device::ServiceDevice;
use dkrt_abi::core_api::CoreApi;

/// Can `track` of the device `core` runs on hold one of our machines? A device without an entry holds none.
pub fn holds<C: CoreApi>(core: &C, track: u32) -> bool {
    track < ServiceDevice::tracks(core.device_id())
}

#[cfg(test)]
mod tests;
