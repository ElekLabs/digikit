use core::mem::discriminant;

use crate::{Control, ControlEvent};
use dkrt_sdk::MAX_CHORDS;

/// One key combination a behaviour acts on: a control role plus the [`EventFlags`](crate::EventFlags) bits that must be set and the bits that must be clear.
///
/// The `CHORDS` list next to each behaviour is the contract the shortcuts matcher reads (design-system.md section 15): while that component has the focus, an event matching one
/// of its chords belongs to it. A unit test per behaviour walks the key space through the behaviour, so a list cannot drift from the code. The role ignores the index of
/// `Trig`, `Page`, `EncoderClick` and `Data` only in a [group](Chord::group) chord; an [exact](Chord::new) chord names one key (`Page(2)`). A list names what the behaviour acts on; a modal window's swallowing of every other key is its own and is not listed.
///
/// Contract: a chord that acts on a release is listed with the chord of the press of that key, and the behaviour takes that press. The view pool decides on the press alone and
/// sends the release to whoever took the press, so a component that acts on a release must have taken the press (a test over every list checks it).
///
/// The layout is the C `dk_chord` of <dk/platform/ui.h> (five words), so a `CHORDS` list is the very table `dk_ui_view_set_chords` keeps by pointer: no conversion and no second copy.
/// A test of the system package's glue compares size and offsets with the header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Chord {
    /// A `dk_input_kind`: `INPUT_KEY` for a key, `INPUT_ENCODER` for a turn.
    kind: u32,
    /// A `dk_key` for a key, the encoder for a turn.
    control: u32,
    /// 1 for the key group that holds `control`, 0 for that key.
    group: u32,
    set: u32,
    clear: u32,
}

/// A list of chords that fits `dk_ui_view_set_chords` (at most [`MAX_CHORDS`](dkrt_sdk::MAX_CHORDS)): every `CHORDS` const passes through it, so a list that grows past the limit stops the build.
pub const fn checked_chords(list: &'static [Chord]) -> &'static [Chord] {
    assert!(
        list.len() <= MAX_CHORDS,
        "a chord list is at most MAX_CHORDS long"
    );
    list
}

impl Chord {
    /// The exact key `control` (the index of a `Trig`, `Page`, `EncoderClick` or `Data` counts) with the flag bits `set` all set and the bits `clear` all clear.
    pub const fn new(control: Control, set: u8, clear: u8) -> Chord {
        Chord::make(control, 0, set, clear)
    }

    /// Every key of the role of `control` (all TRIG keys, all page keys, all encoder clicks, all data encoders; `control`'s index is ignored).
    pub const fn group(control: Control, set: u8, clear: u8) -> Chord {
        Chord::make(control, 1, set, clear)
    }

    const fn make(control: Control, group: u32, set: u8, clear: u8) -> Chord {
        assert!(
            control.is_valid(),
            "a chord names a key index in the range of its role"
        );
        let (kind, code) = control.input_code();
        Chord {
            kind,
            control: code,
            group,
            set: set as u32,
            clear: clear as u32,
        }
    }

    /// Whether the chord names a key group and not one key.
    pub const fn is_group(&self) -> bool {
        self.group != 0
    }

    pub const fn control(&self) -> Control {
        Control::from_input_code(self.kind, self.control)
    }

    /// The bits the event's flags must have set.
    pub const fn set(&self) -> u8 {
        self.set as u8
    }

    /// The bits the event's flags must have clear.
    pub const fn clear(&self) -> u8 {
        self.clear as u8
    }

    /// Whether `event` is this chord.
    pub fn matches(&self, event: &ControlEvent) -> bool {
        let bits = event.flags().bits();
        let control = self.control();
        let key = if self.is_group() {
            discriminant(&control) == discriminant(&event.control())
        } else {
            control == event.control()
        };
        let (set, clear) = (self.set(), self.clear());
        key && bits & set == set && bits & clear == 0
    }
}

#[cfg(test)]
mod tests;
