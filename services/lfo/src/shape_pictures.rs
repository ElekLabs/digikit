use crate::picture::build;
use crate::shape::{MAX_SHAPES, RANGE, SAMPLES};
use core::ptr::{addr_of_mut, read_volatile, write_volatile};
use dkrt_svc_bitmap as bitmap;
use dkrt_svc_bitmap::{Graph, Tile, NONE, TILE_W};

// zero: `.bss`. Code never copies it (a copy would be a `.rodata` object, which the packer refuses past its alignment): a slot is rewritten word by word.
static mut GRAPHS: [Graph; MAX_SHAPES] = [NONE; MAX_SHAPES];
static mut MASK: [u32; TILE_W] = [0; TILE_W];

fn slot(number: u32) -> Option<usize> {
    if RANGE.contains(number) {
        Some((number - RANGE.lo) as usize)
    } else {
        None
    }
}

/// The graph slot `i` (`i < MAX_SHAPES`).
unsafe fn at(i: usize) -> *mut Graph {
    (addr_of_mut!(GRAPHS) as *mut Graph).add(i)
}

/// Builds the graph of the shape in slot `i` and publishes it (the tile store and handshake are `dkrt_svc_bitmap::publish`).
///
/// # Safety
/// `i < MAX_SHAPES`; one writer at a time (`Records::apply` and `Provider::detach`).
pub unsafe fn publish(i: usize, samples: &[i16; SAMPLES], unipolar: bool) {
    let g = at(i);
    bitmap::retract(g);
    bitmap::publish(g, addr_of_mut!(MASK) as *mut u32, &build(samples), unipolar);
}

/// Withdraws the graph of slot `i`: the hook gives the cell the stock vector from now on.
///
/// # Safety
/// `i < MAX_SHAPES`.
pub unsafe fn retract(i: usize) {
    bitmap::retract(at(i));
}

/// The result of [`lookup`] for a number with no shape: the hook sets the stock table offset of the SIN tile vector (12), since the LFO plays the stock sine for a wave that is empty. Not a valid address.
pub const STOCK_SIN: *const u8 = 1 as *const u8;

/// What the hook at the vector pick of the cell calls (UI task): the pointer to the vector header of the graph for wave `wave` (the cell's unclamped wave argument), with the
/// unipolar byte stored at `flag`; [`STOCK_SIN`] when `wave` is one of the added waves and no module keeps it (the LFO plays the stock sine for it); null otherwise (the hook then leaves the stock vector).
///
/// `vtable` is the vtable word of the stock tile vector the hook read (the first word of its first `Bitmap`): it is copied into the four elements whenever it differs from what they hold. Only this
/// function writes it and only the UI task calls it, so no reader sees a half-written word. A `vtable` of 0 gives null.
///
/// # Safety
/// `flag` is valid for one byte (the cell's frame).
pub unsafe fn lookup(wave: u32, vtable: u32, flag: *mut u8) -> *const u8 {
    let i = match slot(wave) {
        Some(i) => i,
        None => return core::ptr::null(),
    };
    let g = at(i);
    if vtable == 0 {
        return core::ptr::null();
    }
    if read_volatile(bitmap::valid_word(g)) == 0 {
        return STOCK_SIN;
    }
    let mut k = 0;
    while k < 4 {
        let w = bitmap::vtable_word(g, k);
        if read_volatile(w) != vtable {
            write_volatile(w, vtable);
        }
        k += 1;
    }
    write_volatile(flag, read_volatile(bitmap::unipolar_word(g)) as u8);
    g as *const u8
}

/// The tiles of the graph of wave number `number` while it is published (what the cell would blit).
pub fn tiles_of(number: u32) -> Option<[Tile; 4]> {
    let i = slot(number)?;
    unsafe { bitmap::tiles_of(at(i)) }
}

/// A word that changes with the published pictures of the slots (0 when none is published): the state view of the contract suite.
pub fn digest() -> u32 {
    let mut d = 0u32;
    let mut i = 0;
    while i < MAX_SHAPES {
        d = unsafe { bitmap::digest(d, at(i), i as u32 + 1) };
        i += 1;
    }
    d
}
