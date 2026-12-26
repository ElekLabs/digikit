//! The Fx arrays of the 129 kits of the project, as the rules read and write them (`KitWords`).
//!
//! Kit `k` is at `data + first + k * stride`, where `data` is the project's data block (`*(*project_ptr + 0x10)`) and `first` and `stride` are port facts (`ProjectLink::kit_anchors`, the
//! device's `kit_skew` and `array_off`). The stride may be odd, so a halfword is read and written a byte at a time (`CoreApi::rd16`, `wr16`).
use super::kit_words::{KitWords, ALL_KITS};
use super::project_link::ProjectLink;
use crate::image::{device_facts, value_index, w};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::iw;

/// The project's data block sits at this offset of the `Project` object.
const DATA_AT: u32 = 0x10;

pub(crate) struct KitArrays<'a, C: CoreApi> {
    core: &'a C,
    inf: *const u32,
    first: u32,
    stride: u32,
}

impl<'a, C: CoreApi> KitArrays<'a, C> {
    /// The arrays of the kits now, or none (the port gives no layout, or the firmware has no project yet).
    ///
    /// # Safety
    /// `inf` is the bound table; the UI task runs it.
    pub(crate) unsafe fn of(core: &'a C, inf: *const u32, link: &dyn ProjectLink) -> Option<Self> {
        let anchors = link.kit_anchors();
        if anchors.stride == 0 || anchors.project_ptr == 0 {
            return None;
        }
        let facts = device_facts(core.device_id())?;
        let project = core.rd(anchors.project_ptr);
        let data = if project == 0 {
            0
        } else {
            core.rd(project + DATA_AT)
        };
        (data != 0).then(|| KitArrays {
            core,
            inf,
            first: data.wrapping_add(anchors.first_array(facts.kit_skew, iw(inf, w::ARRAY_OFF))),
            stride: anchors.stride,
        })
    }

    fn at(&self, kit: usize, row: usize, word: usize) -> u32 {
        debug_assert!(kit < ALL_KITS);
        // SAFETY: `inf` is the bound table, which `of` was given
        let index = unsafe { value_index(self.inf, row, word) };
        self.first
            .wrapping_add((kit as u32).wrapping_mul(self.stride))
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
