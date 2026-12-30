//! A set of slots 0 to 127.

/// One bit per slot 0 to 127 (byte `slot / 8`, bit `slot % 8`), the layout of the hooks' bitmaps. All zero is the empty set.
#[derive(Clone, Copy)]
pub struct SlotSet([u8; 16]);

impl SlotSet {
    /// The slots of a hooks' bitmap.
    pub const fn of_bits(bits: [u8; 16]) -> SlotSet {
        SlotSet(bits)
    }
    /// The set of one slot (a slot past 127 is not in any set: the set is empty).
    pub fn one(slot: u32) -> SlotSet {
        let mut set = SlotSet([0; 16]);
        if slot < 128 {
            set.0[(slot / 8) as usize] |= 1 << (slot % 8);
        }
        set
    }
    pub fn is_empty(&self) -> bool {
        self.0 == [0; 16]
    }
    /// Add the slots of `other`.
    pub fn merge(&mut self, other: &SlotSet) {
        let mut at = 0;
        while at < 16 {
            self.0[at] |= other.0[at];
            at += 1;
        }
    }
    /// The lowest slot of the set, if any.
    pub fn first(&self) -> Option<u32> {
        let mut at = 0;
        while at < 16 {
            if self.0[at] != 0 {
                return Some(at as u32 * 8 + self.0[at].trailing_zeros());
            }
            at += 1;
        }
        None
    }
    /// Remove and return the lowest slot of the set.
    pub fn take_first(&mut self) -> Option<u32> {
        let slot = self.first()?;
        self.0[(slot / 8) as usize] &= !(1 << (slot % 8));
        Some(slot)
    }
}
