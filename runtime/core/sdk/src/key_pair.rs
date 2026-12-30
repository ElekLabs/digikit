//! `KeyPair`: the keys of one binding, the key to hold and the range to press. The one rule for two bindings that cannot both be active: same hold key and overlapping press ranges.
use crate::key_range::KeyRange;

/// Hold `hold`, press a key of `press`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeyPair {
    hold: u8,
    press: KeyRange,
}

impl KeyPair {
    pub const fn new(hold: u8, press: KeyRange) -> KeyPair {
        KeyPair { hold, press }
    }

    /// The free entry of a table.
    pub const fn none() -> KeyPair {
        KeyPair::new(0, KeyRange::none())
    }

    pub const fn hold(&self) -> u8 {
        self.hold
    }

    pub const fn press(&self) -> KeyRange {
        self.press
    }

    /// Hold and press range are keys of the table, and the hold key is not in the range.
    pub fn is_valid(&self) -> bool {
        self.press.is_valid()
            && self.hold != 0
            && usize::from(self.hold) < crate::DEV_KEYS
            && self.press.contains(u32::from(self.hold)).is_none()
    }

    /// Two bindings of these pairs cannot both be active: the same hold key and a shared press key.
    pub fn clashes(&self, other: &KeyPair) -> bool {
        self.hold == other.hold && self.press.overlaps(&other.press)
    }

    /// The press index of `pressed` while `held(key)` says which keys are down: the place in the range when the hold key is held.
    pub fn completed_by(&self, pressed: u32, held: impl Fn(u32) -> bool) -> Option<u32> {
        let index = self.press.contains(pressed)?;
        held(u32::from(self.hold)).then_some(index)
    }
}

#[cfg(test)]
mod tests;
