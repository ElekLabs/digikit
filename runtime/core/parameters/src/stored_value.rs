//! One value in the firmware: the only code that asks for its object, reads it and writes it.
use crate::write_gate::AdmittedTrack;
use dkrt_abi::parameter::{RowCode, Track};
use dkrt_abi::provider::Status;
use dkrt_sdk::E_NOT_FOUND;

/// What a write is, as the last three arguments of the firmware's setter (finding 238 section 7.1): record a step lock while live recording, send MIDI out, tell the page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Write {
    /// The base value only, also during live recording.
    Base,
    /// As a turn of the knob: recorded as a step lock in live recording, and sent over MIDI.
    Turn,
    /// A value from outside: recorded as a step lock in live recording, and not sent back over MIDI. That is the result of a stock CC, though stock does not take every CC
    /// through this setter (docs/design/midi-seam.md).
    Received,
}

impl Write {
    fn switches(self) -> [u32; 3] {
        match self {
            Write::Base => [0, 0, 1],
            Write::Turn => [1, 1, 1],
            Write::Received => [1, 0, 1],
        }
    }
}

/// The firmware's functions of a parameter value. None of them checks the track.
pub trait ParameterFirmware {
    /// The parameter object of `code` on `track` (`cf.param.fn.object_of`): 0 for none. `E_MISSING` on a device that lacks a function of a value, and
    /// `E_SET_NO_PROJECT` before the project is made: the firmware is not asked for an object then.
    fn object_of(&self, code: RowCode, track: Track) -> Result<usize, Status>;
    /// The object's value of `code` (vtable slot 10).
    fn value(&self, object: usize, code: RowCode) -> i32;
    /// The stock setter (`cf.param.fn.set_value`), which limits `raw` to the range of the parameter. `switches` are its last three arguments.
    fn set_value(&self, object: usize, code: RowCode, raw: i32, track: Track, switches: [u32; 3]);
}

/// The stored value of one parameter on one track, while its object is at hand.
pub struct StoredValue<'a, F: ParameterFirmware> {
    firmware: &'a F,
    object: usize,
    code: RowCode,
    track: Track,
}

impl<'a, F: ParameterFirmware> StoredValue<'a, F> {
    /// The value of `code` on a track the gate admitted; `E_NOT_FOUND` when the firmware has no object for it, else the refusal of `object_of`.
    pub fn at(firmware: &'a F, code: RowCode, admitted: AdmittedTrack) -> Result<Self, Status> {
        let track = admitted.track();
        match firmware.object_of(code, track)? {
            0 => Err(E_NOT_FOUND),
            object => Ok(StoredValue {
                firmware,
                object,
                code,
                track,
            }),
        }
    }

    /// The raw value (unit * 256): a halfword in the firmware.
    pub fn read(&self) -> i32 {
        i32::from(self.firmware.value(self.object, self.code) as i16)
    }

    pub fn write(&self, raw: i32, write: Write) {
        self.firmware
            .set_value(self.object, self.code, raw, self.track, write.switches());
    }
}

#[cfg(test)]
pub(crate) mod fake;
#[cfg(test)]
mod tests;
