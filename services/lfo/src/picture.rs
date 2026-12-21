//! `lfo` service, the picture of a shape: what the MOD page draws for a wave number of a loaded shape (docs/plans/extension-model.md E6 item 1b, finding 149 "Graph").
//!
//! The page does not draw a curve. Its cell blits `Bitmap` tiles of one period (28 x 15 pixels, 1 bit per pixel, column-major) from a `std::vector<Bitmap>` of four
//! tiles that it picks from a RAM table of seven vectors. A shape gets the same: one vector of four tiles, drawn by [`draw`] from the 32 samples and handed to the
//! cell by the UI-task hook at the vector pick (`lfo_ui_graph` in `dks/src/hooks-ui.s`, through `shape_pictures::lookup`). The service never changes what the firmware keeps.
//!
//! The tile and vector layout the cell reads, the mask and the `valid` handshake of publishing are in `dkrt-svc-bitmap`; this module only draws the four tiles of a shape; `shape_pictures` keeps them.
//!
//! Which element the cell takes depends on the signs of the LFO speed and depth (the two values it splits at 63: finding 149). The four elements of every stock wave
//! are, with `v(t)` the wave: element 2 = `v(t)`, element 3 = `v(-t)` (time reversed), element 0 = `-v(t)`, element 1 = `-v(-t)`. Measured on TRI, SIN, SQR, SAW, EXPO and
//! RAMP; for an odd wave (TRI, SIN, SQR, SAW) `v(-t) = -v(t)`, so there are two pictures, and for the unipolar waves (EXPO, RAMP) four. A shape gets the four.
//!
//! The row of a sample `v` (Q31) is `7 - round(7 v)` (round half up): 0 for +1, 7 (the middle row) for 0, 14 for -1. A unipolar shape has rows 0 to 7 (and 7 to 14 mirrored), as the stock EXPO and RAMP.
//!
use crate::shape::SAMPLES;
pub use dkrt_svc_bitmap::{Tile, MASK_WORD, TILE_W};

/// The row of the value 0.
const MID: i32 = 7;
/// A jump of this many rows between neighbouring columns is drawn as a full vertical line in the later column (the stock tiles of SQR, SAW, EXPO and RAMP do it); a smaller step
/// gives each column the rows up to the middle of the step.
const JUMP: i32 = 7;

/// `2^32 / 28`, rounded down: the phase step of a tile column (27 columns stay below 2^32).
const COLUMN_PHASE: u32 = 153_391_689;

/// The row of Q31 sample `v`: `7 - round(7 v)` with round half up (an arithmetic shift), 0 to 14.
fn row_of(v: i32) -> i32 {
    // Q31 -> Q15 first: 7 * v does not fit 32 bits otherwise
    let t = ((v >> 16) * 7 + (1 << 14)) >> 15;
    let t = if t > MID {
        MID
    } else if t < -MID {
        -MID
    } else {
        t
    };
    MID - t
}

/// The row of each column: the shape at the phase of the column (`reversed`: at the phase of the mirrored time, `1 - t`).
fn rows(samples: &[i16; SAMPLES], reversed: bool) -> [i32; TILE_W] {
    let mut r = [0i32; TILE_W];
    let mut c = 0;
    while c < TILE_W {
        let k = if reversed { (TILE_W - c) % TILE_W } else { c };
        r[c] = row_of(interp(samples, (k as u32).wrapping_mul(COLUMN_PHASE)));
        c += 1;
    }
    r
}

/// The pixel words of a row curve. The column before column 0 is column 27 (the tile repeats).
fn columns(rows: &[i32; TILE_W]) -> Tile {
    let mut t = [0u32; TILE_W];
    let mut c = 0;
    while c < TILE_W {
        let r = rows[c];
        let p = rows[(c + TILE_W - 1) % TILE_W];
        // the rows of this column: from its own row towards the previous one, up to the middle of the step (a tie goes to this column); a jump fills the whole step
        let (lo, hi) = if (r - p).abs() >= JUMP {
            (r.min(p), r.max(p))
        } else if p > r {
            (r, (r + p) / 2)
        } else {
            ((r + p + 1) / 2, r)
        };
        let mut k = lo;
        while k <= hi {
            t[c] |= 1 << (31 - k);
            k += 1;
        }
        c += 1;
    }
    t
}

/// The four tiles of a shape in the order of the elements of the vector: element 0 `-v(t)`, element 1 `-v(-t)`, element 2 `v(t)`, element 3 `v(-t)`.
pub fn draw(samples: &[i16; SAMPLES]) -> [Tile; 4] {
    let fwd = rows(samples, false);
    let rev = rows(samples, true);
    let mut mf = fwd;
    let mut mr = rev;
    let mut c = 0;
    while c < TILE_W {
        mf[c] = 2 * MID - fwd[c];
        mr[c] = 2 * MID - rev[c];
        c += 1;
    }
    [columns(&mf), columns(&mr), columns(&fwd), columns(&rev)]
}

/// The value of 32 samples at a 32-bit phase, as signed Q31: the sample at the top 5 bits and the next, linearly interpolated with the next 15 bits (integer
/// arithmetic only; the product of the difference and the 15-bit fraction fits 32 bits). The wave stubs of `core/lfo-table` give the same value from their cells; the graph
/// takes its pictures from this one.
///
/// No panic path: no bounds check and no overflow check. Both indexes are below `SAMPLES` by construction (`phase >> 27` is at most 31, and `j` is masked), and the
/// arithmetic wraps.
#[inline]
pub fn interp(s: &[i16; SAMPLES], phase: u32) -> i32 {
    let i = (phase >> 27) as usize;
    let j = (i + 1) & (SAMPLES - 1);
    let f = ((phase >> 12) & 0x7fff) as i32;
    // SAFETY: i <= 31 and j <= 31, `SAMPLES` is 32
    let (a, b) = unsafe { (*s.get_unchecked(i) as i32, *s.get_unchecked(j) as i32) };
    (a << 16).wrapping_add(b.wrapping_sub(a).wrapping_mul(f).wrapping_shl(1))
}

#[cfg(test)]
mod tests;
