//! The number of a pool slot.

/// One of the `DK_UI_VIEWS` (4) slots of the pool. A raw number becomes a slot only here, so no slot is ever indexed by an unchecked number.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SlotIndex(u8);

impl SlotIndex {
    /// The number of slots.
    const COUNT: u32 = 4;

    /// The slots in order.
    pub const ALL: [SlotIndex; 4] = [Self(0), Self(1), Self(2), Self(3)];

    /// The slot of a number, or `None` when it is not below `DK_UI_VIEWS`.
    pub const fn from_number(number: u32) -> Option<Self> {
        if number < Self::COUNT {
            Some(Self(number as u8))
        } else {
            None
        }
    }

    pub(crate) const fn number(self) -> u32 {
        self.0 as u32
    }

    /// The position in an array of `COUNT` slots; the mask is what keeps the index in range without a test.
    pub(crate) const fn position(self) -> usize {
        (self.0 & (Self::COUNT as u8 - 1)) as usize
    }
}
