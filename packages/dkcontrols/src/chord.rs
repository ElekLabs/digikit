use core::mem::discriminant;

use crate::{Control, ControlEvent};

/// One key combination a behaviour acts on: a control role plus the [`EventFlags`](crate::EventFlags) bits that must be set and the bits that must be clear.
///
/// The `CHORDS` list next to each behaviour is the contract the shortcuts matcher reads (design-system.md section 15): while that component has the focus, an event matching one
/// of its chords belongs to it. A unit test per behaviour walks the key space through the behaviour, so a list cannot drift from the code. The role ignores the index of
/// `Trig`, `Page`, `EncoderClick` and `Data`. A list names what the behaviour acts on; a modal window's swallowing of every other key is its own and is not listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    control: Control,
    set: u8,
    clear: u8,
}

impl Chord {
    /// `control` with the flag bits `set` all set and the bits `clear` all clear.
    pub const fn new(control: Control, set: u8, clear: u8) -> Chord {
        Chord {
            control,
            set,
            clear,
        }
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
        discriminant(&self.control) == discriminant(&event.control())
            && bits & self.set == self.set
            && bits & self.clear == 0
    }
}
