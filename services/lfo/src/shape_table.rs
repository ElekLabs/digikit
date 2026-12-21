//! `lfo` service, the owner's table of shapes: whether a module keeps each wave number, its name, whether it is unipolar and its 32 samples, and the pure functions over it: the lookups of
//! the UI task (`shape`, `name_of`, `highest`, ...) and the interpolation the graph uses. Who keeps a number is the platform table's fact (`crate::waves::Waves::consumer`), not
//! this table's. The wave the LFO plays is not here: the samples reach the platform table `lfo_waves` through [`crate::waves::Waves`]. This table is a named static (the UI hooks of the file
//! reach it by symbol), written and read in the UI task only.
use crate::shape::{Shape, FREE, MAX_SHAPES, NAME_LEN, RANGE, SAMPLES};
use core::ptr::{addr_of, addr_of_mut};

// FREE only initialises the table (zero: `.bss`). Code never copies it: a copy of a whole shape would be a `.rodata` object, which the packer refuses past its alignment
// (the arena's alignment is 16). A shape is freed by clearing `kept` alone: every reader tests it first.
pub(crate) static mut SHAPES: [Shape; MAX_SHAPES] = [FREE; MAX_SHAPES];

pub(crate) fn slot(number: u32) -> Option<usize> {
    crate::shape::shape_index(number)
}

/// The table index of `number` when a module keeps a shape there.
pub(crate) fn kept(t: &[Shape; MAX_SHAPES], number: u32) -> Option<usize> {
    match slot(number) {
        Some(i) if t[i].kept => Some(i),
        _ => None,
    }
}

/// The samples of the shape with wave number `number`, if a module keeps it.
pub fn shape(number: u32) -> Option<[i16; SAMPLES]> {
    let t = unsafe { &*addr_of!(SHAPES) };
    kept(t, number).map(|i| t[i].samples)
}

/// The name of the shape with wave number `number` (4 characters), if a module keeps it.
pub fn name_of(number: u32) -> Option<[u8; NAME_LEN]> {
    let t = unsafe { &*addr_of!(SHAPES) };
    kept(t, number).map(|i| t[i].name)
}

/// The highest wave number a loaded shape has (0 when none is loaded).
///
/// The only writers (`Records::apply`, `Provider::detach`) and the readers (the WAVE maximum, the name formatter) run in the UI task, so no reader sees half of a change.
pub fn highest() -> u32 {
    let t = unsafe { &*addr_of!(SHAPES) };
    let mut hi = 0;
    let mut i = 0;
    while i < MAX_SHAPES {
        if t[i].kept {
            hi = RANGE.lo + i as u32;
        }
        i += 1;
    }
    hi
}

/// Writes the name of the shape that the WAVE parameter value `value` (`wave << 8`; the stock formatter ignores the low byte) names, `width` characters at most (a name stops at
/// its first NUL), then a NUL, and returns the number of characters. A wave number that no module keeps but that is at or below [`highest`] (a gap the sticky allocator can
/// leave, or one above the highest loaded one) gets `width` dashes ("----", "---" on the three-character formatter): the LFO plays the sine for it, so the page says the number is
/// empty. 0 when no shape is loaded at all or the number is outside the range: nothing is written and the stock formatter runs. `out` has room for `width + 1` bytes.
///
/// # Safety
/// `out` is valid for `width + 1` bytes.
pub unsafe fn name_into(value: i32, out: *mut u8, width: usize) -> usize {
    let wave = (value >> 8) as u32;
    let name = match name_of(wave) {
        Some(n) => n,
        None => {
            if wave < RANGE.lo || wave > RANGE.hi || highest() == 0 {
                return 0;
            }
            [b'-'; NAME_LEN]
        }
    };
    let cap = if width < NAME_LEN { width } else { NAME_LEN };
    let mut n = 0;
    while n < cap && name[n] != 0 {
        *out.add(n) = name[n];
        n += 1;
    }
    *out.add(n) = 0;
    n
}

/// Is the shape with wave number `number` unipolar (false for a number no module keeps: the fallback is the sine)?
pub fn unipolar_of(number: u32) -> bool {
    let t = unsafe { &*addr_of!(SHAPES) };
    kept(t, number).map_or(false, |i| t[i].unipolar)
}

/// Shapes in the table.
pub fn used() -> usize {
    let t = unsafe { &*addr_of!(SHAPES) };
    let mut n = 0;
    let mut i = 0;
    while i < MAX_SHAPES {
        if t[i].kept {
            n += 1;
        }
        i += 1;
    }
    n
}

/// Write slot `i`: the shape with `name` and `samples`. `i < MAX_SHAPES`. `kept` is written last: every reader tests it first.
pub(crate) fn put(i: usize, unipolar: bool, name: [u8; NAME_LEN], samples: &[i16; SAMPLES]) {
    let t = unsafe { &mut *addr_of_mut!(SHAPES) };
    t[i].unipolar = unipolar;
    t[i].name = name;
    t[i].samples = *samples;
    t[i].kept = true;
}

/// Free slot `i` (clear `kept`; every reader tests it first). `i < MAX_SHAPES`.
pub(crate) fn free(i: usize) {
    let t = unsafe { &mut *addr_of_mut!(SHAPES) };
    t[i].kept = false;
}
