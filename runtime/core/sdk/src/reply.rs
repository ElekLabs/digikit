//! Our words in the DSP's reply record, as the ColdFire reads the record: the least significant bytes of some 24-bit samples of its rows
//! (`[dsp.reply]` of `sdk/decl`, docs/findings/257). No other byte of a row is ours.

pub use crate::gen_reply::*;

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

#[cfg(test)]
mod tests;
