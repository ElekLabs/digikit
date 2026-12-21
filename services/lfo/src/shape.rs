use dkrt_sdk::sticky::Range;

/// Samples of one shape.
pub const SAMPLES: usize = 32;
/// Shapes the store holds: the format ceiling of the wave rows (`[limits.max] lfo_waves` of sdk/sdk.toml, `dkrt_sdk::limits::LFO_WAVES`). A device has the rows of its own `[limits] lfo_waves`
/// (at most this): the table's capacity decides how many shapes a boot keeps (`Waves::range`), so the store is sized once for every device.
pub const MAX_SHAPES: usize = dkrt_sdk::limits::LFO_WAVES;
/// The widest range of wave numbers of the shapes: 7 (the first above RAND) up, `MAX_SHAPES` of them, all below 0x80. The UI hooks test this range inline (`tests/route.rs`); a device's
/// range is its table's (`Waves::range`).
pub const RANGE: Range = Range {
    lo: 7,
    hi: 7 + MAX_SHAPES as u32 - 1,
};
/// Bytes of the name of a shape.
pub const NAME_LEN: usize = 4;

/// `repr(C)` with `kept` first: a loop over the table that compares the address of the `kept` of the element after the last one with a running pointer makes a relocated
/// word that points at the end of `SHAPES`, not past it (`shift_bss_words` of patchkit accepts a word up to the end of `.bss` only).
#[derive(Clone, Copy)]
#[repr(C)]
pub(crate) struct Shape {
    /// a module keeps this wave number: the rest of the entry is valid
    pub(crate) kept: bool,
    /// the shape is unipolar: no sample is negative
    pub(crate) unipolar: bool,
    pub(crate) name: [u8; NAME_LEN],
    /// the record's samples
    pub(crate) samples: [i16; SAMPLES],
}

pub(crate) const FREE: Shape = Shape {
    kept: false,
    unipolar: false,
    name: [0; NAME_LEN],
    samples: [0; SAMPLES],
};

/// The index into the shape table of the wave number `number`: `None` outside `RANGE`. The one place that maps a number to a cell of the table (`eval` reads it too).
#[inline]
pub fn shape_index(number: u32) -> Option<usize> {
    const _: () = assert!(RANGE.hi - RANGE.lo + 1 == MAX_SHAPES as u32);
    let idx = number.wrapping_sub(RANGE.lo);
    if idx < MAX_SHAPES as u32 {
        Some(idx as usize)
    } else {
        None
    }
}
