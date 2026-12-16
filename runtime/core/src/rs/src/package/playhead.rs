//! The playhead of the device (`dkrt_abi::playhead`): the one `Playhead` owner and the audio host that carries it, chosen by the device's `[capabilities] dsp`.
//!
//! - `sharc` (Digitakt II, Digitone II): `DspLinkHost`. `publish` is a live write of window 3 word 3 through the DSP link; `raw` is header word 2 of the last reply
//!   record, read by `core/dsp-link`'s `dl_playhead`.
//! - `peer` (Syntakt): the peer voice host has no source yet, so `PeerHost` answers `Err(NoSource)` to both calls and the caller logs it; `none` is the same.
//!
//! The functions at the bottom are what a page's SDK call reaches: `select(track)`, `clear()` and `position(track)`. Calling them from the UI task only.
use super::link::lk;
use crate::package::resident::platform::PLATFORM;
use core::ptr::addr_of_mut;
use dkrt_abi::dsp_kind::DspKind;
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_abi::playhead::{Error, Host, Playhead, Position};

extern "C" {
    /// `core/dsp-link`: `int dl_playhead(u32 *word)` stores header word 2 of the last reply record and returns 0, or returns -1 when the image has no record address. It resolves to 0 when the module
    /// is not in the image (`[object] optional`).
    fn dl_playhead();
}

/// The Digitakt II and Digitone II: the DSP link.
pub struct DspLinkHost;

impl Host for DspLinkHost {
    fn publish(&mut self, wire: u32) -> Result<(), Error> {
        lk().set_playhead_track(wire);
        Ok(())
    }

    fn raw(&mut self) -> Result<u32, Error> {
        if core::hint::black_box(dl_playhead as usize) == 0 {
            return Err(Error::NoSource);
        }
        let f: unsafe extern "C" fn(*mut u32) -> i32 =
            unsafe { core::mem::transmute(dl_playhead as unsafe extern "C" fn()) };
        let mut word = 0u32;
        if unsafe { f(&mut word) } < 0 {
            return Err(Error::NoSource);
        }
        Ok(word)
    }
}

/// A host with no playhead source: every call answers `Err(NoSource)`.
pub struct AbsentHost;

impl Host for AbsentHost {
    fn publish(&mut self, _wire: u32) -> Result<(), Error> {
        Err(Error::NoSource)
    }

    fn raw(&mut self) -> Result<u32, Error> {
        Err(Error::NoSource)
    }
}

/// The host of this device by its capability, never by its name.
pub enum DeviceHost {
    Dsp(DspLinkHost),
    Absent(AbsentHost),
}

impl DeviceHost {
    pub fn of(kind: DspKind) -> DeviceHost {
        match kind {
            DspKind::Sharc => DeviceHost::Dsp(DspLinkHost),
            DspKind::Peer | DspKind::None => DeviceHost::Absent(AbsentHost),
        }
    }
}

impl Host for DeviceHost {
    fn publish(&mut self, wire: u32) -> Result<(), Error> {
        match self {
            DeviceHost::Dsp(h) => h.publish(wire),
            DeviceHost::Absent(h) => h.publish(wire),
        }
    }

    fn raw(&mut self) -> Result<u32, Error> {
        match self {
            DeviceHost::Dsp(h) => h.raw(),
            DeviceHost::Absent(h) => h.raw(),
        }
    }
}

#[cfg(test)]
mod tests;

static mut PLAYHEAD: Option<Playhead<DeviceHost>> = None;

fn owner() -> &'static mut Playhead<DeviceHost> {
    // the UI task is the only caller
    let slot = unsafe { &mut *addr_of_mut!(PLAYHEAD) };
    slot.get_or_insert_with(|| Playhead::new(DeviceHost::of(DspKind::of(PLATFORM.device_id()))))
}

/// Publish the playhead of `track` (the track the page shows). The same track again is harmless.
pub fn select(track: u32) -> Result<(), Error> {
    owner().select(track)
}

/// Publish none (the page closed). The same call again is harmless.
pub fn clear() -> Result<(), Error> {
    owner().clear()
}

/// Where the voice of the selected `track` is playing: the sample frame and whether it is sounding now.
pub fn position(track: u32) -> Result<Position, Error> {
    owner().position(track)
}
