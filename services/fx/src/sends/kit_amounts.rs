//! `KitAmounts`: the 16 send amounts of a kit, in its Sound objects. The only code that reads and writes those words.
//!
//! The amount of send cell `c` for track `t` is the high byte of the halfword `idx[c]` of the array of `Sound[t]` in the kit object. In the project's part the 16 amounts of a kit
//! are its 8 words: word `w` holds track `2w` in its high byte and track `2w + 1` in its low byte.
use crate::image::send_layout::*;
use crate::image::{tracks, WORDS};
use crate::project_part::{KitWords, ProjectKits, Words};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::iw;

const _: () = assert!(AMOUNTS == 2 * WORDS);
/// The largest send amount.
const MOST: u8 = 127;

/// The words of the amounts of a kit.
pub(super) fn pack(amounts: &[u8; AMOUNTS]) -> Words {
    let mut out = [0; WORDS];
    for (w, v) in out.iter_mut().enumerate() {
        *v = u16::from_be_bytes([amounts[2 * w], amounts[2 * w + 1]]);
    }
    out
}

/// Amounts from any bytes: none above the largest.
pub(super) fn clamped(mut amounts: [u8; AMOUNTS]) -> [u8; AMOUNTS] {
    for a in &mut amounts {
        *a = (*a).min(MOST);
    }
    amounts
}

pub(super) struct KitAmounts<'a, C: CoreApi> {
    core: &'a C,
    inf: *const u32,
    tracks: usize,
}

impl<'a, C: CoreApi> KitAmounts<'a, C> {
    /// # Safety
    /// `inf` is the bound table; the UI task runs it.
    pub(super) unsafe fn new(core: &'a C, inf: *const u32) -> Self {
        KitAmounts {
            core,
            inf,
            tracks: tracks(core),
        }
    }

    /// The halfword of the send of cell `cell` in track `track` of the kit object at `kit`.
    fn at(&self, kit: u32, cell: usize, track: usize) -> u32 {
        // SAFETY: `inf` is the bound table, which `new` was given
        unsafe {
            kit.wrapping_add(iw(self.inf, w::SOUND_OFF))
                .wrapping_add(iw(self.inf, w::SOUND_STRIDE).wrapping_mul(track as u32))
                + SOUND_ARRAY
                + 2 * iw(self.inf, w::IDX0 + cell)
        }
    }

    /// The amount of track `track` (0 for a track the device does not have).
    pub(super) fn get(&self, kit: u32, cell: usize, track: usize) -> u8 {
        if track >= self.tracks {
            return 0;
        }
        // SAFETY: the address is inside the kit object the firmware owns
        let raw = unsafe { self.core.rd16(self.at(kit, cell, track)) };
        (raw >> 8).clamp(0, i32::from(MOST)) as u8
    }

    fn set(&self, kit: u32, cell: usize, track: usize, amount: u8) {
        if track >= self.tracks {
            return;
        }
        // SAFETY: as above
        unsafe {
            self.core
                .wr16(self.at(kit, cell, track), i32::from(amount.min(MOST)) << 8)
        }
    }

    pub(super) fn read(&self, kit: u32, cell: usize) -> [u8; AMOUNTS] {
        core::array::from_fn(|t| self.get(kit, cell, t))
    }

    pub(super) fn write(&self, kit: u32, cell: usize, amounts: &[u8; AMOUNTS]) {
        for (t, a) in amounts.iter().enumerate() {
            self.set(kit, cell, t, *a);
        }
    }

    /// The amounts of the project's kits as the rules of the part see them: a row is a send cell, its words the amounts.
    pub(super) fn of_project(self, kits: ProjectKits) -> ProjectAmounts<'a, C> {
        ProjectAmounts {
            amounts: self,
            kits,
        }
    }
}

pub(crate) struct ProjectAmounts<'a, C: CoreApi> {
    amounts: KitAmounts<'a, C>,
    kits: ProjectKits,
}

impl<C: CoreApi> KitWords for ProjectAmounts<'_, C> {
    fn get(&self, kit: usize, cell: usize, word: usize) -> u16 {
        let kit = self.kits.object(kit);
        u16::from_be_bytes([
            self.amounts.get(kit, cell, 2 * word),
            self.amounts.get(kit, cell, 2 * word + 1),
        ])
    }

    fn set(&mut self, kit: usize, cell: usize, word: usize, value: u16) {
        let kit = self.kits.object(kit);
        for (i, a) in value.to_be_bytes().into_iter().enumerate() {
            self.amounts.set(kit, cell, 2 * word + i, a);
        }
    }
}
