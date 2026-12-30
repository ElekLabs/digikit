//! A NUL padded text field of the collections of the machines and fx services.

/// The length of the NUL-terminated text in a field.
pub fn len_of(s: &[u8]) -> usize {
    let mut n = 0;
    while n < s.len() && s[n] != 0 {
        n += 1;
    }
    n
}
