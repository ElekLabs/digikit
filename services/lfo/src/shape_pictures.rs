//! `lfo` service, the published pictures: one vector of four tiles for each wave number that a module keeps, in a named static (`GRAPHS`) that the graph hook of the MOD page finds
//! by symbol. [`ShapePictures`] is the owner and the only writer; [`lookup`] is what the hook calls, and it never enters the owner.
use crate::shape::{shape_index, MAX_SHAPES, RANGE};
use core::ptr::{addr_of_mut, read_volatile, write_volatile};
use dkrt_abi::dev_addr::DevAddr;
use dkrt_svc_bitmap as bitmap;
use dkrt_svc_bitmap::{Graph, Tile, NONE, TILE_W};

// zero: `.bss`. Code never copies it (a copy would be a `.rodata` object, which the packer refuses past its alignment): a slot is rewritten word by word.
static mut GRAPHS: [Graph; MAX_SHAPES] = [NONE; MAX_SHAPES];
static mut MASK: [u32; TILE_W] = [0; TILE_W];

/// The graph slot `i` (`i < MAX_SHAPES`).
unsafe fn at(i: usize) -> *mut Graph {
    (addr_of_mut!(GRAPHS) as *mut Graph).add(i)
}

/// The owner of the published pictures: the only writer of `GRAPHS`. The readers below run without it, as the hook of the MOD page does. The owner `Lfo` holds the one value.
pub struct ShapePictures(());

impl ShapePictures {
    /// The owner of no published picture: a new owner starts with every cell on the stock vector, whatever an owner before it left in the static.
    pub(crate) fn new() -> ShapePictures {
        for number in RANGE.lo..RANGE.lo + MAX_SHAPES as u32 {
            ShapePictures(()).retract(number);
        }
        ShapePictures(())
    }

    /// Publishes the four `tiles` of the shape at wave number `number` (the tile store and handshake are `dkrt_svc_bitmap::publish`). Safe to repeat. Does nothing for a
    /// number outside the range.
    pub fn publish(&mut self, number: u32, tiles: &[Tile; 4], unipolar: bool) {
        if let Some(i) = shape_index(number) {
            // SAFETY: `i < MAX_SHAPES`; `&mut self` makes this the one writer (`Lfo::add_shape` and `Provider::detach`)
            unsafe {
                let g = at(i);
                bitmap::retract(g);
                let mask = addr_of_mut!(MASK) as *mut u32;
                // the graph and the mask are statics of this file: the host's map places each whole first (no code on the device), then the words are addresses in them
                let _ = DevAddr::of_static(g);
                let _ = DevAddr::of_static(addr_of_mut!(MASK));
                bitmap::publish(g, mask, tiles, unipolar, |p| DevAddr::of_static(p).get());
            }
        }
    }

    /// Withdraws the picture at wave number `number`: the hook gives the cell the stock vector from now on. Safe to repeat.
    pub fn retract(&mut self, number: u32) {
        if let Some(i) = shape_index(number) {
            // SAFETY: `i < MAX_SHAPES`; `&mut self` makes this the one writer
            unsafe { bitmap::retract(at(i)) };
        }
    }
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
    let i = match shape_index(wave) {
        Some(i) => i,
        None => return core::ptr::null(),
    };
    let g = at(i);
    if vtable == 0 {
        return core::ptr::null();
    }
    // the valid word is the handshake of the tile store (the four tiles are whole), not a second record of who keeps the wave: `publish` and `retract` are called with the shape table's changes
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
    let i = shape_index(number)?;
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
