//! The control word of an effect row, which tells the DSP's smoother what to do with the knob words: bits 0 to 7 the
//! stepped knobs, whose words the module gets as they are; bits 8 to 31 the number of the row's last jump. The row takes
//! every word at once when this word differs from the one of its last block. The fx service writes it on a device
//! (`services/fx/src/knobs/row_controls.rs`).

#[derive(Clone, Copy, Default)]
pub(crate) struct RowControl {
    stepped: u8,
    jumps: u32,
}

impl RowControl {
    pub(crate) fn set_stepped(&mut self, mask: u8) {
        self.stepped = mask;
    }

    /// The next block takes every knob word and MIX as written.
    pub(crate) fn jump(&mut self) {
        self.jumps += 1;
    }

    pub(crate) fn word(self) -> u32 {
        self.jumps << 8 | u32::from(self.stepped)
    }
}

/// Bit `j` for each knob `j` that `stepped` says has steps.
pub(crate) fn stepped_mask(stepped: impl Iterator<Item = bool>) -> u8 {
    stepped
        .take(8)
        .enumerate()
        .fold(0, |mask, (j, stepped)| mask | u8::from(stepped) << j)
}
