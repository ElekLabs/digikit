//! `KeyRange`: the keys a binding's press can be, as logical key numbers. One key is a range of count 1; a group of consecutive keys (the 16 track keys `DK_KEY_TRIG(1..16)`) is
//! the first key and a count. The one range rule (the shortcuts service and patchkit): the binding table, the record rule (`rule.rs`) and the key walk ask the range, none of them repeats the arithmetic.
use crate::DEV_KEYS as KEY_SLOTS;

/// Consecutive logical keys, `first` to `first + count - 1`. A value; the empty range (count 0) is never valid.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeyRange {
    first: u8,
    count: u8,
}

impl KeyRange {
    /// A range that is not checked: [`KeyRange::is_valid`] says whether it is a range of the key table.
    pub const fn new(first: u8, count: u8) -> KeyRange {
        KeyRange { first, count }
    }

    /// One key.
    pub const fn single(key: u8) -> KeyRange {
        KeyRange::new(key, 1)
    }

    /// The empty range of a free table entry.
    pub const fn none() -> KeyRange {
        KeyRange::new(0, 0)
    }

    pub const fn first(&self) -> u8 {
        self.first
    }

    pub const fn count(&self) -> u8 {
        self.count
    }

    /// The place of `key` in the range (0 for the first key), `None` when it is not in it.
    pub fn contains(&self, key: u32) -> Option<u32> {
        let first = u32::from(self.first);
        if self.count > 0 && key >= first && key - first < u32::from(self.count) {
            Some(key - first)
        } else {
            None
        }
    }

    /// Do the two ranges share a key? An empty range shares none.
    pub fn overlaps(&self, other: &KeyRange) -> bool {
        self.count > 0
            && other.count > 0
            && u32::from(self.first) < u32::from(other.first) + u32::from(other.count)
            && u32::from(other.first) < u32::from(self.first) + u32::from(self.count)
    }

    /// A range of the key table: not `DK_KEY_NONE`, at least one key, every key below `KEY_SLOTS`.
    pub fn is_valid(&self) -> bool {
        self.first != 0
            && self.count > 0
            && usize::from(self.first) + usize::from(self.count) <= KEY_SLOTS
    }

    /// The `index`th key of the range (`None` past its end).
    pub fn key(&self, index: u32) -> Option<u8> {
        (index < u32::from(self.count)).then(|| self.first + index as u8)
    }
}

#[cfg(test)]
mod tests;
