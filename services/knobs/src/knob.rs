//! [`Knob`]: a knob of the device's own sound, named by the owner of its stock row and its place in the sound's values. The name is the same over the OS versions
//! of a device (finding 249), and it is the item number of the knob's `TargetId`.

/// A device knob. Rows that share a `(owner, place)` hold one stored value: they are one knob.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Knob {
    pub(crate) owner: u8,
    pub(crate) place: u8,
}

impl Knob {
    pub const fn new(owner: u8, place: u8) -> Knob {
        Knob { owner, place }
    }

    /// The item number: small, so that a saved name is short.
    pub const fn item(self) -> u32 {
        (self.owner as u32) << 8 | self.place as u32
    }

    /// The knob of an item number; `None` for a number no knob has.
    pub const fn of_item(item: u32) -> Option<Knob> {
        if item > u16::MAX as u32 {
            return None;
        }
        Some(Knob::new((item >> 8) as u8, item as u8))
    }
}

#[cfg(test)]
mod tests;
