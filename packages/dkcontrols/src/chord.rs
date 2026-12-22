use core::mem::discriminant;

use crate::{Control, ControlEvent};

/// One key combination a behaviour acts on: a control role plus the [`EventFlags`](crate::EventFlags) bits that must be set and the bits that must be clear.
///
/// The `CHORDS` list next to each behaviour is the contract the shortcuts matcher reads (design-system.md section 15): while that component has the focus, an event matching one
/// of its chords belongs to it. A unit test per behaviour walks the key space through the behaviour, so a list cannot drift from the code. The role ignores the index of
/// `Trig`, `Page`, `EncoderClick` and `Data` only in a [group](Chord::group) chord; an [exact](Chord::new) chord names one key (`Page(2)`). A list names what the behaviour acts on; a modal window's swallowing of every other key is its own and is not listed.
///
/// Contract: a chord that acts on a release is listed with the chord of the press of that key, and the behaviour takes that press. The view pool decides on the press alone and
/// sends the release to whoever took the press, so a component that acts on a release must have taken the press (a test over every list checks it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    control: Control,
    group: bool,
    set: u8,
    clear: u8,
}

impl Chord {
    /// The exact key `control` (the index of a `Trig`, `Page`, `EncoderClick` or `Data` counts) with the flag bits `set` all set and the bits `clear` all clear.
    pub const fn new(control: Control, set: u8, clear: u8) -> Chord {
        Chord {
            control,
            group: false,
            set,
            clear,
        }
    }

    /// Every key of the role of `control` (all TRIG keys, all page keys, all encoder clicks, all data encoders; `control`'s index is ignored).
    pub const fn group(control: Control, set: u8, clear: u8) -> Chord {
        Chord {
            control,
            group: true,
            set,
            clear,
        }
    }

    /// Whether the chord names a key group and not one key.
    pub const fn is_group(&self) -> bool {
        self.group
    }

    pub const fn control(&self) -> Control {
        self.control
    }

    /// The bits the event's flags must have set.
    pub const fn set(&self) -> u8 {
        self.set
    }

    /// The bits the event's flags must have clear.
    pub const fn clear(&self) -> u8 {
        self.clear
    }

    /// Whether `event` is this chord.
    pub fn matches(&self, event: &ControlEvent) -> bool {
        let bits = event.flags().bits();
        let key = if self.group {
            discriminant(&self.control) == discriminant(&event.control())
        } else {
            self.control == event.control()
        };
        key && bits & self.set == self.set && bits & self.clear == 0
    }
}

#[cfg(test)]
mod tests;
