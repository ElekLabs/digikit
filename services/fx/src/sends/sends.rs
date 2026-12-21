//! The send state `SendState` and its static `DKRT_FXS`, the info table of the send cells, and the route an effect row has in the settings.
use super::*;
use crate::image;
use core::ptr::addr_of_mut;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp;
use dkrt_abi::mem::iw;

#[repr(C, align(4))]
pub struct SendState {
    pub magic: u32,
    /// Send cells in use, loader count last seen, passes left until it counts as still, restores done, turns found, DSP words sent, failed, puts.
    pub used: u32,
    pub nsound: u32,
    pub settle: u32,
    pub restores: u32,
    pub turns: u32,
    pub sent: u32,
    pub errors: u32,
    pub puts: u32,
    /// The tracks (bit mask) whose Sound array gets the stored amounts before it is read.
    pub restore: u32,
    /// Per effect row: the routes the effect allows (`ROUTE_*` bits) and its default route (`ROUTE_*`), from its record.
    pub allow: [u8; dsp::MAX_FX],
    pub dflt: [u8; dsp::MAX_FX],
    /// Per effect row: 1 when it runs on a send bus, its cell + 1, the length of its module id and the id.
    pub route: [u8; dsp::MAX_FX],
    pub cell: [u8; dsp::MAX_FX],
    pub idlen: [u8; dsp::MAX_FX],
    /// Per cell: its effect row + 1.
    pub row: [u8; SEND_MAX],
    pub id: [[u8; 32]; dsp::MAX_FX],
    /// The amounts, one byte for each track.
    pub amt: [[u8; TRACKS]; dsp::MAX_FX],
    /// The amount words the DSP row has taken, and the ones handed to the link as live values.
    pub dsp: [[u32; 4]; dsp::MAX_FX],
    pub want: [[u32; 4]; dsp::MAX_FX],
    /// The live kit object last seen (the 16 Sound objects lie in it), and for each cell and track the raw value last written to or read from `Sound[idx]` (-1: none).
    pub kit: u32,
    pub shown: [[i32; TRACKS]; SEND_MAX],
    pub zero_wait: [[u8; TRACKS]; SEND_MAX],
    pub(crate) name: [[u8; 16]; SEND_MAX],
    pub(crate) short: [[u8; 8]; SEND_MAX],
}

#[no_mangle]
pub static mut DKRT_FXS: SendState = unsafe { core::mem::zeroed() };

pub(crate) fn ss() -> &'static mut SendState {
    unsafe { &mut *addr_of_mut!(DKRT_FXS) }
}

/// Does effect row `k` run on a send bus (the FX view lists the send effects before the master effects).
#[inline]
pub fn is_send(k: usize) -> bool {
    k < dsp::MAX_FX && ss().route[k] != 0
}

/// Send effects loaded (CAPACITY `used`).
#[inline]
pub fn used() -> u32 {
    ss().used
}

/// `inf` (a bound table of the effect pages, or null) when this device has send cells (at least one), else null.
unsafe fn with_cells(inf: *const u32) -> *const u32 {
    if inf.is_null() || iw(inf, w::CELLS) == 0 {
        return core::ptr::null();
    }
    inf
}

/// The info table when this image has send cells, else null.
pub(crate) unsafe fn info<C: CoreApi>(core: &C) -> *const u32 {
    with_cells(image::info(core))
}

/// The cells of the send page this image has (the CAPACITY limit of `SEND_SLOTS`): 0 without effect pages in this image or on a device with no send page.
pub unsafe fn slots<C: CoreApi>(core: &C) -> u32 {
    cells(info(core))
}

/// The same from the table that `Fx::start` bound, for a call that has no core (the resident query).
pub fn bound_slots() -> u32 {
    // SAFETY: the bound table is this crate's static, null before `bind`
    unsafe { cells(with_cells(image::bound())) }
}

unsafe fn cells(inf: *const u32) -> u32 {
    if inf.is_null() {
        return 0;
    }
    iw(inf, w::CELLS).min(SEND_MAX as u32)
}

/// The count cell of the track FX key's list: 2 (the send page follows the stock page) while a cell is in use, else 0 (the stock list).
#[inline]
pub(crate) unsafe fn publish_count<C: CoreApi>(core: &C, inf: *const u32) {
    core.wr(iw(inf, w::COUNT), if ss().used != 0 { 2 } else { 0 });
}

/// The routes of a record's flags word: (allowed `ROUTE_*` bits, default `ROUTE_*`). The loader has checked the word.
pub(crate) fn routes_of(flags: u32) -> (u8, u8) {
    let mut allow = 0;
    if flags & FXF_NOMASTER == 0 {
        allow |= ROUTE_MASTER;
    }
    if flags & FXF_SEND != 0 {
        allow |= ROUTE_SEND;
    }
    (
        allow,
        if flags & FXF_DEFAULT_SEND != 0 {
            ROUTE_SEND
        } else {
            ROUTE_MASTER
        },
    )
}

/// The route effect row `k` has in the settings, as `ROUTE_*`: the stored one when the effect allows it, else its default. UI task.
pub(crate) unsafe fn saved_route<C: CoreApi>(core: &C, k: usize) -> u8 {
    let s = ss();
    let mut key = [0u8; KEY_MAX];
    let kn = key_of(&mut key, b"fx/route/", &s.id[k], s.idlen[k] as usize);
    let mut v = [0u8; 4];
    if core.settings_get(&key[..kn], &mut v) == 1 {
        let r = if v[0] == 1 {
            ROUTE_SEND
        } else if v[0] == 0 {
            ROUTE_MASTER
        } else {
            0
        };
        if r != 0 && s.allow[k] & r != 0 {
            return r;
        }
    }
    s.dflt[k]
}
