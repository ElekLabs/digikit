use dkrt_sdk::input;

/// The flags word of a stock key event (finding 202 section 1, **[V]**, identical on all three devices). The word is the one
/// `dk_input_event.flags` carries (`<dk/platform/input_event.h>`; the bits are declared once, in `[input]` of sdk/decl): bit 0 down, 1 FUNC held, 2 double, 3 repeat, 4 tap, 5 hold, 6 long hold. A release without tap (another key went down, or the
/// encoder was turned) must not act: behaviours test [`tap`](EventFlags::tap), not "not down".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventFlags {
    bits: u8,
}

impl EventFlags {
    pub const DOWN: u8 = input::INPUT_FLAG_DOWN as u8;
    pub const FUNC: u8 = input::INPUT_FLAG_FUNC as u8;
    pub const DOUBLE: u8 = input::INPUT_FLAG_DOUBLE as u8;
    pub const REPEAT: u8 = input::INPUT_FLAG_REPEAT as u8;
    pub const TAP: u8 = input::INPUT_FLAG_TAP as u8;
    pub const HOLD: u8 = input::INPUT_FLAG_HOLD as u8;
    pub const LONG_HOLD: u8 = input::INPUT_FLAG_LONG_HOLD as u8;

    pub const fn from_bits(bits: u8) -> EventFlags {
        EventFlags { bits }
    }

    pub const fn bits(&self) -> u8 {
        self.bits
    }

    /// Down (1) or up (0).
    pub const fn down(&self) -> bool {
        self.bits & Self::DOWN != 0
    }

    /// FUNC held: at the press from the FUNC state, at the release from the memory of the press.
    pub const fn func(&self) -> bool {
        self.bits & Self::FUNC != 0
    }

    /// The same key as the previous press, less than 32 ticks after it.
    pub const fn double(&self) -> bool {
        self.bits & Self::DOUBLE != 0
    }

    /// An auto-repeat record (200 ms after the press, then every 66.7 ms).
    pub const fn repeat(&self) -> bool {
        self.bits & Self::REPEAT != 0
    }

    /// The release of the last pressed key, whatever the hold time.
    pub const fn tap(&self) -> bool {
        self.bits & Self::TAP != 0
    }

    /// Set on the 6th repeat record.
    pub const fn hold(&self) -> bool {
        self.bits & Self::HOLD != 0
    }

    /// Set on the 22nd repeat record; replaces the hold flag.
    pub const fn long_hold(&self) -> bool {
        self.bits & Self::LONG_HOLD != 0
    }
}
