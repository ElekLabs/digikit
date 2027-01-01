//! The playhead of the device (`dkrt_abi::playhead`): the one `Playhead` owner and the audio host that carries it, chosen by the device's `[capabilities] dsp`.
//!
//! - `sharc` (Digitakt II, Digitone II): `DspLinkHost`. `publish` is a live write of window 3 word 3 through the DSP link (the track + 1 and the generation of the selection); `raw` is header word 2 of the last reply
//!   record, read by `core/dsp-link`'s `dl_playhead`.
//! - `peer` (Syntakt): `PeerHost`. `publish` hands the selection to `core/peer-audio` (`peer_audio_playhead_select`), `raw` is the answer word of the receiver's last frame (`peer_audio_playhead`);
//!   the module keeps the selection and answers 0 (no word) while the receiver is not up, 1 with the word when it is. An image without the module has no source: both calls answer `Err(NoSource)`. `none` has no source either.
//!
//! The functions at the bottom are what a page's SDK call reaches: `select(track)`, `clear()` and `position(track)`. Calling them from the UI task only. A refusal is logged as a `PLAYHEAD_REFUSED` error the first
//! time of its cause, so a page that asks at every redraw says it once (`Playhead::first_refusal`).
use super::link::lk;
use crate::package::resident::dlog;
use crate::package::resident::links;
use crate::package::resident::platform::PLATFORM;
use core::cell::{RefCell, RefMut};
use dkrt_abi::dsp_kind::DspKind;
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_abi::playhead::{Error, Host, Playhead, Position};
use dkrt_abi::ui_task::UiTask;

// The other modules' playhead calls are rows of the resident table (`resident::links`): 0 when their module is not in the image.
// `core/dsp-link`: `int dl_playhead(u32 *word)` stores header word 2 of the last reply record and returns 0, or returns -1 when the image has no record address.
// `core/peer-audio`: `int peer_audio_playhead_select(u32 wire)` and `int peer_audio_playhead(u32 *word)`, `peer_audio_playhead_select` returns 0, `peer_audio_playhead` 1 with the word, 0 without an answer, -1 when it cannot (runtime/platform/peer-audio/src/main/playhead.h).

/// The Digitakt II and Digitone II: the DSP link.
pub struct DspLinkHost;

impl Host for DspLinkHost {
    fn publish(&mut self, wire: u32) -> Result<(), Error> {
        lk().set_playhead_track(wire);
        Ok(())
    }

    fn raw(&mut self) -> Result<Option<u32>, Error> {
        let at = links::dl_playhead();
        if at == 0 {
            return Err(Error::NoSource);
        }
        let f: unsafe extern "C" fn(*mut u32) -> i32 =
            unsafe { dkrt_abi::dev_fn!(dkrt_abi::dev_addr::DevAddr::of_fn(at).get()) };
        let mut word = 0u32;
        if unsafe { f(&mut word) } < 0 {
            return Err(Error::NoSource);
        }
        // the DSP writes the word only while a track is selected: before it has taken the selection the record holds the stock firmware's
        Ok(lk().playhead_applied().then_some(word))
    }
}

/// The Syntakt: the peer voice host of `core/peer-audio`.
pub struct PeerHost;

impl Host for PeerHost {
    fn publish(&mut self, wire: u32) -> Result<(), Error> {
        let at = links::peer_audio_playhead_select();
        if at == 0 {
            return Err(Error::NoSource);
        }
        let f: unsafe extern "C" fn(u32) -> i32 =
            unsafe { dkrt_abi::dev_fn!(dkrt_abi::dev_addr::DevAddr::of_fn(at).get()) };
        if unsafe { f(wire) } < 0 {
            return Err(Error::NoSource);
        }
        Ok(())
    }

    fn raw(&mut self) -> Result<Option<u32>, Error> {
        let at = links::peer_audio_playhead();
        if at == 0 {
            return Err(Error::NoSource);
        }
        let f: unsafe extern "C" fn(*mut u32) -> i32 =
            unsafe { dkrt_abi::dev_fn!(dkrt_abi::dev_addr::DevAddr::of_fn(at).get()) };
        let mut word = 0u32;
        let status = unsafe { f(&mut word) };
        if status < 0 {
            return Err(Error::NoSource);
        }
        // 1: the receiver answered; 0: it is not up, or has not applied the selection yet
        Ok((status > 0).then_some(word))
    }
}

/// A host with no playhead source: every call answers `Err(NoSource)`.
pub struct AbsentHost;

impl Host for AbsentHost {
    fn publish(&mut self, _wire: u32) -> Result<(), Error> {
        Err(Error::NoSource)
    }

    fn raw(&mut self) -> Result<Option<u32>, Error> {
        Err(Error::NoSource)
    }
}

/// The host of this device by its capability, never by its name.
pub enum DeviceHost {
    Dsp(DspLinkHost),
    Peer(PeerHost),
    Absent(AbsentHost),
}

impl DeviceHost {
    pub fn of(kind: DspKind) -> DeviceHost {
        match kind {
            DspKind::Sharc => DeviceHost::Dsp(DspLinkHost),
            DspKind::Peer => DeviceHost::Peer(PeerHost),
            DspKind::None => DeviceHost::Absent(AbsentHost),
        }
    }
}

impl Host for DeviceHost {
    fn publish(&mut self, wire: u32) -> Result<(), Error> {
        match self {
            DeviceHost::Dsp(h) => h.publish(wire),
            DeviceHost::Peer(h) => h.publish(wire),
            DeviceHost::Absent(h) => h.publish(wire),
        }
    }

    fn raw(&mut self) -> Result<Option<u32>, Error> {
        match self {
            DeviceHost::Dsp(h) => h.raw(),
            DeviceHost::Peer(h) => h.raw(),
            DeviceHost::Absent(h) => h.raw(),
        }
    }
}

/// `dk_playhead_position`: 1, the frame and the module's slot while the voice of `track` sounds, 0 when it does not, else the negative cause (`-Error::cause`).
///
/// # Safety
/// `frame` and `slot` are each null or point at a writable `u32`; the UI task calls it.
pub unsafe extern "C" fn dk_playhead_position(track: u32, frame: *mut u32, slot: *mut u32) -> i32 {
    match position(track) {
        Ok(p) => {
            if !frame.is_null() {
                *frame = p.frame;
            }
            if !slot.is_null() {
                *slot = p.slot;
            }
            p.active as i32
        }
        Err(e) => -(e.cause() as i32),
    }
}

/// `dk_playhead_select`: publish `track`, or none when it is negative.
///
/// # Safety
/// The UI task calls it.
pub unsafe extern "C" fn dk_playhead_select(track: i32) {
    // a refusal is logged once by the owner's wrapper; the call has no status
    let _ = if track < 0 {
        clear()
    } else {
        select(track as u32)
    };
}

#[cfg(test)]
mod tests;

/// The one playhead of the device, made on the first call (the UI task is the only caller).
static PLAYHEAD: UiTask<RefCell<Option<Playhead<DeviceHost>>>> = UiTask::new(RefCell::new(None));

fn owner() -> RefMut<'static, Playhead<DeviceHost>> {
    RefMut::map(PLAYHEAD.get().borrow_mut(), |slot| {
        slot.get_or_insert_with(|| Playhead::new(DeviceHost::of(DspKind::of(PLATFORM.device_id()))))
    })
}

/// Say a refusal once for its cause (the `PLAYHEAD_REFUSED` error event). One copy of the log call for every caller.
#[inline(never)]
fn refused(error: Error, track: u32) {
    if owner().first_refusal(error) {
        // SAFETY: the UI task is the only caller, as for every `dlog::ev` of the package
        unsafe {
            dlog::ev(
                dkrt_sdk::logk::PLAYHEAD_REFUSED,
                dkrt_sdk::logk::F_ERROR,
                [error.cause(), track, 0, 0, 0],
            )
        };
    }
}

/// The result passes through unchanged; a refusal is said once.
fn reported<T>(result: Result<T, Error>, track: u32) -> Result<T, Error> {
    if let Err(error) = result {
        refused(error, track);
    }
    result
}

/// Publish the playhead of `track` (the track the page shows). The same track again is harmless.
pub fn select(track: u32) -> Result<(), Error> {
    let result = owner().select(track);
    reported(result, track)
}

/// Publish none (the page closed). The same call again is harmless.
pub fn clear() -> Result<(), Error> {
    let result = owner().clear();
    reported(result, 0)
}

/// Where the voice of the selected `track` is playing: the sample frame and whether it is sounding now.
pub fn position(track: u32) -> Result<Position, Error> {
    let result = owner().position(track);
    reported(result, track)
}
