//! Our bytes in the DSP's reply record (`[dsp.reply]` of `sdk/decl`, docs/findings/257): the words in the least significant bytes of some 24-bit
//! samples of the rows, as the ColdFire reads the record, and the meaning of the status bytes of the header. No other byte of a record is ours.

pub use crate::gen_reply::*;

/// A diagnostic word the ColdFire does not have: nobody asked the DSP for the table (`DK_REPLY_UNKNOWN`).
pub const UNKNOWN: u32 = u32::MAX;

mod who;

pub use who::Who;

/// The record byte that holds byte `i` (0 the lowest) of word `word`.
pub const fn byte_of(word: usize, i: usize) -> usize {
    FIRST_BYTE
        + ROW_BYTES * (word / WORDS_PER_ROW)
        + SAMPLE_BYTES * (4 * (word % WORDS_PER_ROW) + i)
}

/// Word `word` of a record.
pub fn get(record: &[u8], word: usize) -> u32 {
    let mut b = [0; 4];
    for (i, v) in b.iter_mut().enumerate() {
        *v = record[byte_of(word, i)];
    }
    u32::from_le_bytes(b)
}

/// Writes word `word` of a record; every other byte stays.
pub fn put(record: &mut [u8], word: usize, value: u32) {
    for (i, v) in value.to_le_bytes().into_iter().enumerate() {
        record[byte_of(word, i)] = v;
    }
}

/// The byte that core/dsp-link writes in every block: the block count and the fault count, which stays at its maximum.
pub const fn status(blocks: u32, faults: u32) -> u8 {
    let faults = if faults as usize > FAULT_MAX {
        FAULT_MAX as u32
    } else {
        faults
    };
    ((faults << FAULT_SHIFT) | (blocks & BEAT_MASK as u32)) as u8
}

#[cfg(test)]
mod tests;
