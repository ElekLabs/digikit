//! The shape types and limits every part of the `lfo` service shares: how many shapes, how long, which wave numbers, the entry of the table and the record a module gives.
//! The parts of the service import this file and nothing of each other.
use dkrt_abi::provider::Status;
use dkrt_sdk::records::LEN_LFO_SHAPE;
use dkrt_sdk::sticky::Range;
use dkrt_sdk::E_FORMAT;

/// Samples of one shape.
pub const SAMPLES: usize = 32;
/// Shapes the store holds: the format ceiling of the wave rows (`[limits.max] lfo_waves` of sdk/decl, `dkrt_sdk::limits::LFO_WAVES`). A device has the rows of its own `[limits] lfo_waves`
/// (at most this): the table's capacity decides how many shapes a boot keeps (`Waves::range`), so the store is sized once for every device.
/// It is not the largest number of the devices (`gen_resources::shapes::MAX`): the saved map (`lfo.shapes`) has this many words, so its size must not
/// change with a device file.
pub const MAX_SHAPES: usize = dkrt_sdk::limits::LFO_WAVES;
/// The widest range of wave numbers of the shapes: 7 (the first above RAND) up, `MAX_SHAPES` of them, all below 0x80. The UI hooks test this range inline (`tests/shape_index.rs`); a device's
/// range is its table's (`Waves::range`).
pub const RANGE: Range = Range {
    lo: 7,
    hi: 7 + MAX_SHAPES as u32 - 1,
};
const _: () = assert!(RANGE.hi < 0x80, "the numbers stay below the stock sign bit");
/// Bytes of a shape record's body: the key, the name and the samples (the record is [`LEN_LFO_SHAPE`] bytes with its 8-byte header).
pub const BODY_LEN: usize = LEN_LFO_SHAPE as usize - 8;
/// Bytes of the name of a shape.
pub const NAME_LEN: usize = 4;

/// `repr(C)` with `kept` first: a loop over the table that compares the address of the `kept` of the element after the last one with a running pointer makes a relocated
/// word that points at the end of `SHAPES`, not past it (`shift_bss_words` of patchkit accepts a word up to the end of `.bss` only).
#[derive(Clone, Copy)]
#[repr(C)]
pub(crate) struct Shape {
    /// a module keeps this wave number: the rest of the entry is valid. The owner of the fact is the platform table's consumer of the row (`Waves::consumer`); this flag is its
    /// mirror for the hooks of the file, which run with no core in hand and so cannot ask the table. `ShapeTable` is its only writer.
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

/// A shape record of a module, read from its body: the key, the name, the 32 samples and whether the shape is unipolar (no sample is negative).
pub struct ShapeRecord {
    key: u32,
    name: [u8; NAME_LEN],
    samples: [i16; SAMPLES],
    unipolar: bool,
}

impl ShapeRecord {
    /// Reads `body` (at least `BODY_LEN` bytes: the key, the name, then the samples, big-endian). `E_FORMAT` for a shorter one.
    #[inline(always)]
    pub fn parse(body: &[u8]) -> Result<ShapeRecord, Status> {
        if body.len() < BODY_LEN {
            return Err(E_FORMAT);
        }
        let key = u32::from_be_bytes([body[0], body[1], body[2], body[3]]);
        let mut name = [0u8; NAME_LEN];
        name.copy_from_slice(&body[4..4 + NAME_LEN]);
        let mut samples = [0i16; SAMPLES];
        let mut s = 0;
        let mut neg = false;
        while s < SAMPLES {
            samples[s] = i16::from_be_bytes([body[8 + 2 * s], body[9 + 2 * s]]);
            neg |= samples[s] < 0;
            s += 1;
        }
        Ok(ShapeRecord {
            key,
            name,
            samples,
            unipolar: !neg,
        })
    }

    /// The module's key of the shape (`hash24 << 8`).
    pub fn key(&self) -> u32 {
        self.key
    }

    /// The 4-character name.
    pub fn name(&self) -> [u8; NAME_LEN] {
        self.name
    }

    /// The samples of one period.
    pub fn samples(&self) -> &[i16; SAMPLES] {
        &self.samples
    }

    /// No sample is negative.
    pub fn unipolar(&self) -> bool {
        self.unipolar
    }
}
