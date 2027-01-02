//! `Region`: one reservation of sound memory, as its holder keeps it. It is a ticket: after `release` every call on it finds nothing.

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Region {
    pub(crate) slot: u16,
    /// Which reservation of the slot; 0 is no region.
    pub(crate) generation: u32,
    /// The DSP's word address of the first byte.
    pub(crate) address: u32,
    pub(crate) bytes: u32,
}

impl Region {
    /// The DSP's word address of byte `offset`, a multiple of 4.
    pub fn address(&self, offset: u32) -> u32 {
        self.address + offset / 4
    }

    /// The bytes that were asked for.
    pub fn bytes(&self) -> u32 {
        self.bytes
    }
}
