//! The flags word of a key event.

use dkrt_sdk::input;

/// The flags of a key event (`KeyEvent` +0x10) as core/input reads them. A press has bit 0 (`[input.key_flags] press = 0` of every device file); a repeat is a press with bit 3
/// also set (`repeat = 3`; the value seen is 0x09, finding 155).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeyFlags(u32);

const PRESS: u32 = input::INPUT_FLAG_DOWN;
const REPEAT: u32 = input::INPUT_FLAG_REPEAT;
/// The reserved bit of the flags of a routed event: an up that core/input made up because the receiver lost the key (the view closed).
const SYNTHETIC: u32 = input::UI_KEY_SYNTHETIC;

impl KeyFlags {
    /// The bits of the firmware's flags word that a module is given (`dk_input_event.flags` of `<dk/platform/input_event.h>`; finding 202 section 1): down, FUNC held, double, repeat, tap,
    /// hold, long hold. The firmware stamps them; nothing here times anything. The numbers are declared once, in `[input]` of sdk/decl.
    const EVENT_MASK: u32 = input::INPUT_FLAG_DOWN
        | input::INPUT_FLAG_FUNC
        | input::INPUT_FLAG_DOUBLE
        | input::INPUT_FLAG_REPEAT
        | input::INPUT_FLAG_TAP
        | input::INPUT_FLAG_HOLD
        | input::INPUT_FLAG_LONG_HOLD;

    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }

    /// The flags of the synthetic up of an unwind.
    pub const fn synthetic_up() -> Self {
        Self(SYNTHETIC)
    }

    /// These flags as the flags of a release: the press bit is cleared, whatever the word held.
    pub const fn as_release(self) -> Self {
        Self(self.0 & !PRESS)
    }

    pub const fn raw(self) -> u32 {
        self.0
    }

    /// The firmware's event bits of this word, and no other: the flags of the event a module gets. The word of a made-up release has none.
    pub const fn event_bits(self) -> u32 {
        self.0 & Self::EVENT_MASK
    }

    pub const fn is_press(self) -> bool {
        self.0 & PRESS != 0
    }

    /// A press that is not a repeat. The flag decides, never the state of the table.
    pub const fn is_new_down(self) -> bool {
        self.is_press() && self.0 & REPEAT == 0
    }
}
