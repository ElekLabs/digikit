//! [`Knob`]: a knob of the device's own sound, named by the owner of its stock row and its place in the sound's values. Its item number holds the name and a tag of
//! the row, so that a later OS that numbers its rows differently answers "no such knob" for a saved name, never another knob.
use dkrt_svc_device_knob_rows::{check, StockRow};

/// A device knob. Rows that share a `(owner, place)` hold one stored value: they are one knob.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Knob {
    pub(crate) owner: u8,
    pub(crate) place: u8,
}

/// The bits of the tag in an item number, above the 16 of the name. Those above the tag are the kind of the knob (`parameter::device_scope`).
const TAG_BITS: u32 = 12;

/// The check of a row (the one the midi service saves), folded to the tag's bits.
pub(crate) fn tag(row: &StockRow) -> u32 {
    let c = check(row);
    (c ^ c >> TAG_BITS ^ c >> (2 * TAG_BITS)) & ((1 << TAG_BITS) - 1)
}

impl Knob {
    pub const fn new(owner: u8, place: u8) -> Knob {
        Knob { owner, place }
    }

    /// The item number of the knob of a sound track with the row `row`: small, so that a saved name is short.
    pub fn item(self, row: &StockRow) -> u32 {
        tag(row) << 16 | (self.owner as u32) << 8 | self.place as u32
    }

    /// The name and the tag of an item number; `None` for a number that no knob of a sound track has.
    pub const fn of_item(item: u32) -> Option<(Knob, u32)> {
        if item >> (16 + TAG_BITS) != 0 {
            return None;
        }
        Some((Knob::new((item >> 8) as u8, item as u8), item >> 16))
    }
}

#[cfg(test)]
mod tests;
