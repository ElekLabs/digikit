//! The control word of each effect row (word `FXW_CONTROL`), which tells the DSP's smoother what to do with the knob words that travel with it: bits 0 to 7 the
//! stepped knobs, whose words the module gets as they are; bits 8 to 31 the number of the row's last jump. The DSP takes every word of the row at once when this
//! word differs from the one of its last block, and in the first block that the row runs.
//!
//! `RowControls`: the stepped knobs of each row, the jumps given out, the rows whose words must go out again and the live kit they belong to. All-zero bytes are its
//! start state.
use crate::effects::RowSet;
use dkrt_abi::dsp::MAX_FX;

/// The first bit of the jump number.
const JUMP_AT: u32 = 8;

pub(super) struct RowControls {
    /// The jumps given out so far, one number for all rows: a number is never given twice.
    jumps: u32,
    jump: [u32; MAX_FX],
    stepped: [u8; MAX_FX],
    due: RowSet,
    /// The kit object whose values the rows hold (0: none yet).
    kit: u32,
}

impl RowControls {
    /// An effect arrived in row `k` with the stepped knobs `stepped` (bit `j`: knob `j`): the row jumps to its values.
    pub(super) fn arrive(&mut self, k: usize, stepped: u8) {
        self.stepped[k] = stepped;
        self.jump(k);
    }

    /// Row `k` jumps with its next transfer.
    fn jump(&mut self, k: usize) {
        self.jumps = self.jumps.wrapping_add(1);
        self.jump[k] = self.jumps;
        self.due.insert(k);
    }

    /// The values of the kit or the project are new: every row jumps to them.
    pub(super) fn jump_all(&mut self) {
        for k in 0..MAX_FX {
            self.jump(k);
        }
    }

    /// The live kit is `kit`: another one than the last makes every row jump.
    pub(super) fn follow(&mut self, kit: u32) {
        if self.kit != kit {
            self.kit = kit;
            self.jump_all();
        }
    }

    /// Row `k` has a control word that the link has not been given.
    pub(super) fn due(&self, k: usize) -> bool {
        self.due.contains(k)
    }

    /// The control word of row `k`, taken for a transfer.
    pub(super) fn take(&mut self, k: usize) -> u32 {
        self.due.remove(k);
        self.jump[k] << JUMP_AT | u32::from(self.stepped[k])
    }
}

#[cfg(test)]
mod tests;
