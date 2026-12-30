/// Stock character set A (finding 202 section 4), all three devices: `A-Z`, then the Latin-1 codes C5 C4 D6 DC DF C6 D8 C7 D1 (Å Ä Ö Ü ß Æ Ø Ç Ñ), `0-9`, the symbols
/// `~!@#$%^&()_+-=`, then the space. The order is taken from the finding's description, not from a dump of the table at DT2 `0x44d2e714` **[O]**.
pub const CHAR_SET_A: [u8; 60] =
    *b"ABCDEFGHIJKLMNOPQRSTUVWXYZ\xC5\xC4\xD6\xDC\xDF\xC6\xD8\xC7\xD10123456789~!@#$%^&()_+-= ";

/// The blank.
pub const BLANK: u8 = b' ';

/// The set step of `byte` by `delta` (+1 or -1), wrapping at both ends. A byte outside the set counts as the blank.
pub fn char_step(byte: u8, delta: i32) -> u8 {
    let len = CHAR_SET_A.len() as i32;
    let at = CHAR_SET_A
        .iter()
        .position(|c| *c == byte)
        .unwrap_or(CHAR_SET_A.len() - 1) as i32;
    CHAR_SET_A[(at + delta).rem_euclid(len) as usize]
}
