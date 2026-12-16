//! The flags word of a key event.

/// The flags of a key event (`KeyEvent` +0x10) as core/input reads them. A press has bit 0 (`[input.key_flags] press = 0` of every device file); a repeat is a press with bit 3
/// also set (`repeat = 3`; the value seen is 0x09, finding 155).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeyFlags(u32);

const PRESS: u32 = 1;
const REPEAT: u32 = 8;
/// The reserved bit of the flags of a routed event: an up that core/input made up because the receiver lost the key (the view closed).
const SYNTHETIC: u32 = 0x8000_0000;

impl KeyFlags {
    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }

    /// The flags of the synthetic up of an unwind.
    pub const fn synthetic_up() -> Self {
        Self(SYNTHETIC)
    }

    pub const fn raw(self) -> u32 {
        self.0
    }

    pub const fn is_press(self) -> bool {
        self.0 & PRESS != 0
    }

    /// A press that is not a repeat. The flag decides, never the state of the table.
    pub const fn is_new_down(self) -> bool {
        self.is_press() && self.0 & REPEAT == 0
    }
}
