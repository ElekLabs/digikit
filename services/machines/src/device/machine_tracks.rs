//! Which tracks can hold one of our machines, so that our code may write to them: every track of the Digitakt II and the Digitone II, the 8 digital tracks of the
//! Syntakt (the other 4 are analog and nothing of ours writes to them). The count of each device is in its profile (`DeviceProfile::sound_tracks`), which the parameter store
//! reads too.
use crate::device::device_profile::profile;
use dkrt_abi::core_api::CoreApi;

/// Can `track` of the device `core` runs on hold one of our machines? A device without a profile holds none.
pub fn holds<C: CoreApi>(core: &C, track: u32) -> bool {
    profile(core).is_some_and(|p| track < p.sound_tracks)
}

#[cfg(test)]
mod tests;
