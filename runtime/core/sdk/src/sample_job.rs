//! The per-track sample table record of a module (the DSP section record of kind 2).
/// Validate the version-one sample-table record, kind 2 (little-endian words: kind, local id, records and control byte offsets,
/// four zero words): 16 records of 512 bytes and 16 control sets of 256 bytes, in the initialized image, zero, not overlapping.
pub fn valid_tracks(record: &[u8], image: &[u8]) -> bool {
    if record.len() != 32 || image.len() > u32::MAX as usize {
        return false;
    }
    let word = |i: usize| u32::from_le_bytes(record[i..i + 4].try_into().unwrap());
    let (records, control) = (word(8), word(12));
    let inside = |at: u32, len: u32| {
        at & 3 == 0
            && (at as usize)
                .checked_add(len as usize)
                .is_some_and(|e| e <= image.len())
            && image[at as usize..(at + len) as usize]
                .iter()
                .all(|x| *x == 0)
    };
    word(0) == 2
        && inside(records, TRACK_RECORDS_BYTES)
        && inside(control, TRACK_CONTROL_BYTES)
        && (records >= control + TRACK_CONTROL_BYTES || control >= records + TRACK_RECORDS_BYTES)
        && word(16) == 0
        && word(20) == 0
        && word(24) == 0
        && word(28) == 0
}
pub const TRACK_RECORDS_BYTES: u32 = 512;
pub const TRACK_CONTROL_BYTES: u32 = 256;

#[cfg(test)]
mod tests;
