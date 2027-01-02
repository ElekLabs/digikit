//! The `slot` word of a parameter record whose place is a word of the sound: the word, and the machine of the module that the parameter belongs to. A machine record
//! names its knobs by position, so a parameter without one says its machine itself.

/// A parameter's place on a word with no knob position, as its record holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativeSlot {
    /// The machine's place in the module's machine records.
    pub unit: u8,
    pub word: u8,
}

const MARK: u32 = 0x8000_0000;

impl NativeSlot {
    pub fn encode(self) -> u32 {
        MARK | u32::from(self.unit) << 8 | u32::from(self.word)
    }

    /// The place `slot` names; None: a knob position.
    pub fn decode(slot: u32) -> Option<NativeSlot> {
        (slot & MARK != 0).then_some(NativeSlot {
            unit: (slot >> 8) as u8,
            word: slot as u8,
        })
    }
}
