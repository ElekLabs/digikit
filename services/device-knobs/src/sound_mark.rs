//! Which sound a track holds, as one number: its machine type, its filter type, its name and its kit's name. A sound that is loaded, a kit or a project that
//! comes in, and another machine or filter give another number; a turned knob does not.
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::parameter::Track;
use dkrt_abi::provider::Status;
use dkrt_sdk::proto::E_SET_NO_PROJECT;

use crate::device_knobs::DeviceKnobs;
use crate::host::Host;

/// FNV-1a.
fn mark_of(bytes: impl Iterator<Item = u8>) -> u32 {
    bytes.fold(2_166_136_261, |mark, byte| {
        (mark ^ u32::from(byte)).wrapping_mul(16_777_619)
    })
}

impl<H: Host> DeviceKnobs<H> {
    pub fn sound_mark<C: CoreApi>(&mut self, core: &C, track: Track) -> Result<u32, Status> {
        let now = self.on_track(core, track)?;
        let (sound, kit) = self.host().sound_names(track.0).ok_or(E_SET_NO_PROJECT)?;
        let kind = [now.machine as u8, now.filter.unwrap_or(0)];
        Ok(mark_of(kind.into_iter().chain(sound).chain(kit)))
    }
}

#[cfg(test)]
mod tests;
