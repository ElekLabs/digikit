//! The rules of a parameter call: may it run now, and on which track? A pure decision over the facts of the call.
//!
//! The firmware's setter and its parameter object function check no track, so this gate is all that keeps a caller off a track that is not ours to write (the analog
//! tracks of a device that has them). `StoredValue` takes only an [`AdmittedTrack`], which only this file makes.
use crate::stored_value::Write;
use dkrt_abi::parameter::{
    ParameterInfo, Track, TrackLimits, SCOPE_KIT, SCOPE_MODULE, SCOPE_TRACK,
};
use dkrt_abi::provider::Status;
use dkrt_sdk::{E_CONTEXT, E_CONTRACT, E_HELD, E_RANGE};

/// The facts of one call.
pub struct Moment<H: Fn() -> bool> {
    ui_task: bool,
    tracks: Option<&'static TrackLimits>,
    held: H,
}

impl<H: Fn() -> bool> Moment<H> {
    /// `ui_task`: the call runs in the UI task. `tracks`: the device's (`TrackLimits::of`). `held`: is a mode key held? Asked only for a turn that passed every other
    /// rule, so that a refused track asks the firmware nothing.
    pub fn new(ui_task: bool, tracks: Option<&'static TrackLimits>, held: H) -> Self {
        Moment {
            ui_task,
            tracks,
            held,
        }
    }
}

/// The track the firmware is given for one parameter.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AdmittedTrack(Track);

impl AdmittedTrack {
    pub fn track(self) -> Track {
        self.0
    }
}

/// The rules, in the order they are judged.
pub struct WriteGate;

impl WriteGate {
    /// The owners of the parameters belong to the UI task: a call from another one is refused, reads too.
    pub fn caller<H: Fn() -> bool>(moment: &Moment<H>) -> Result<(), Status> {
        if moment.ui_task {
            Ok(())
        } else {
            Err(E_CONTEXT)
        }
    }

    /// The track for a parameter of `scope`, for a read or a write. A parameter per track takes a track with a sound of ours. A parameter of the kit takes any such
    /// track or the FX track from the caller, and the firmware is given the FX track; a device without one refuses it. A parameter of a module takes any track.
    fn track<H: Fn() -> bool>(
        moment: &Moment<H>,
        scope: u8,
        track: Track,
    ) -> Result<AdmittedTrack, Status> {
        let limits = moment.tracks.ok_or(E_RANGE)?;
        let sound = track.0 < limits.sound_tracks;
        match scope {
            SCOPE_TRACK if sound => Ok(AdmittedTrack(track)),
            SCOPE_KIT => match limits.fx_track {
                Some(fx) if sound || track.0 == fx => Ok(AdmittedTrack(Track(fx))),
                _ => Err(E_RANGE),
            },
            SCOPE_TRACK => Err(E_RANGE),
            // on no track: any number the caller names
            SCOPE_MODULE => Ok(AdmittedTrack(track)),
            _ => Err(E_CONTRACT),
        }
    }

    /// May the parameter of `info` be read, or be written as `write` says, on `track` now? The one decision of a call on a value. A held mode key refuses only a turn, as
    /// the stock parameter page tests it before it turns; a set and a received value land, as the value of a stock CC does.
    pub fn judge<H: Fn() -> bool>(
        moment: &Moment<H>,
        info: &ParameterInfo,
        track: Track,
        write: Option<Write>,
    ) -> Result<AdmittedTrack, Status> {
        Self::caller(moment)?;
        let admitted = Self::track(moment, info.scope, track)?;
        if write == Some(Write::Turn) && (moment.held)() {
            return Err(E_HELD);
        }
        Ok(admitted)
    }
}

#[cfg(test)]
mod tests;
