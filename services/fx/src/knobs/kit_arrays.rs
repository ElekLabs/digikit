//! The Fx arrays of the 129 kits of the project, as the rules read and write them (`KitWords`).
//!
//! The array lies `ARRAY_OFF` bytes into each kit object (`ProjectKits`). The stride of the kits may be odd, so a halfword is read and written a byte at a time (`CoreApi::rd16`, `wr16`).
use crate::image::{value_index, w};
use crate::project_part::{KitWords, ProjectKits};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::iw;

pub(crate) struct KitArrays<'a, C: CoreApi> {
    core: &'a C,
    inf: *const u32,
    kits: ProjectKits,
}

impl<'a, C: CoreApi> KitArrays<'a, C> {
    /// # Safety
    /// `inf` is the bound table; the UI task runs it.
    pub(crate) unsafe fn new(core: &'a C, inf: *const u32, kits: ProjectKits) -> Self {
        KitArrays { core, inf, kits }
    }

    fn at(&self, kit: usize, row: usize, word: usize) -> u32 {
        // SAFETY: `inf` is the bound table, which `new` was given
        let (array, index) =
            unsafe { (iw(self.inf, w::ARRAY_OFF), value_index(self.inf, row, word)) };
        self.kits
            .object(kit)
            .wrapping_add(array)
            .wrapping_add(2 * index)
    }
}

impl<C: CoreApi> KitWords for KitArrays<'_, C> {
    fn get(&self, kit: usize, row: usize, word: usize) -> u16 {
        // SAFETY: the address is inside the kit object the firmware owns
        unsafe { self.core.rd16(self.at(kit, row, word)) as u16 }
    }
    fn set(&mut self, kit: usize, row: usize, word: usize, value: u16) {
        // SAFETY: as above
        unsafe { self.core.wr16(self.at(kit, row, word), i32::from(value)) }
    }
}
