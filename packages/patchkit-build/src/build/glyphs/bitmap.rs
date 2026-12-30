//! The one place that lays glyph pixels out as the firmware's `Bitmap` words: one `u32` per column, bit 31 is row 0 and bit 0 is row 31
//! (the rule of `services/lfo/src/picture.rs`, `t[c] |= 1 << (31 - k)`). The native and the browser build both come through here.

use crate::error::*;

/// Rows a column word holds.
const MAX_ROWS: usize = 32;

/// The column words of one frame given as hex of `w * h` bits, row-major, MSB first (the `frames` of the glyph JSON).
pub(super) fn pack(id: &str, w: usize, h: usize, hex: &str) -> Result<Vec<u32>> {
    if h == 0 || w == 0 {
        return Err(err!("glyph {id}: size {w}x{h}"));
    }
    if h > MAX_ROWS {
        return Err(err!(
            "glyph {id}: {h} rows; a digikit glyph has at most {MAX_ROWS} (one u32 per column)"
        ));
    }
    let bytes = unhex(hex).map_err(|e| err!("glyph {id}: {e}"))?;
    if bytes.len() != (w * h).div_ceil(8) {
        return Err(err!(
            "glyph {id}: a {w}x{h} frame is {} bytes, the JSON has {}",
            (w * h).div_ceil(8),
            bytes.len()
        ));
    }
    let mut columns = vec![0u32; w];
    for y in 0..h {
        for (x, column) in columns.iter_mut().enumerate() {
            let i = y * w + x;
            if bytes[i >> 3] & (0x80 >> (i & 7)) != 0 {
                *column |= 1 << (MAX_ROWS - 1 - y);
            }
        }
    }
    Ok(columns)
}

#[cfg(test)]
mod tests;
