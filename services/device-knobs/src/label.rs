//! [`label`]: the name a person reads of a device knob: the owner's name and the knob's ("Filter Frequency").

/// Write `owner`, a space and `name` into `out`, cut to its length and NUL padded. An owner that the name starts with, or an empty one, is left out.
pub fn label(owner: &[u8], name: &[u8], out: &mut [u8]) {
    out.fill(0);
    let mut n = 0;
    // one byte stays for the NUL
    let last = out.len().saturating_sub(1);
    let mut put = |byte: u8| {
        if n < last {
            out[n] = byte;
            n += 1;
        }
    };
    if !owner.is_empty() && !name.starts_with(owner) {
        owner.iter().for_each(|&b| put(b));
        put(b' ');
    }
    name.iter().for_each(|&b| put(b));
}

#[cfg(test)]
mod tests;
