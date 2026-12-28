//! Where the kit objects of the project are.
//!
//! Kit `k` is at `data + kit_base - kit_skew + k * stride`, where `data` is the project's data block (`*(*project_ptr + 0x10)`), `kit_base` and `stride` are port facts
//! (`ProjectLink::kit_anchors`) and `kit_skew` a device fact.
use super::kit_words::ALL_KITS;
use super::project_link::ProjectLink;
use crate::image::device_facts;
use dkrt_abi::core_api::CoreApi;

/// The project's data block sits at this offset of the `Project` object.
const DATA_AT: u32 = 0x10;

#[derive(Clone, Copy)]
pub(crate) struct ProjectKits {
    first: u32,
    stride: u32,
}

impl ProjectKits {
    /// The kits now, or none (the port gives no layout, or the firmware has no project yet).
    ///
    /// # Safety
    /// The UI task runs it.
    pub(crate) unsafe fn of<C: CoreApi>(core: &C, link: &dyn ProjectLink) -> Option<Self> {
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
        (data != 0).then(|| ProjectKits {
            first: data.wrapping_add(anchors.first_array(facts.kit_skew, 0)),
            stride: anchors.stride,
        })
    }

    /// The address of kit object `kit` (0 to `ALL_KITS - 1`).
    pub(crate) fn object(&self, kit: usize) -> u32 {
        debug_assert!(kit < ALL_KITS);
        self.first
            .wrapping_add((kit as u32).wrapping_mul(self.stride))
    }

    /// The number of the kit whose object is at `object`.
    pub(crate) fn number_of(&self, object: u32) -> Option<usize> {
        (0..ALL_KITS).find(|k| self.object(*k) == object)
    }
}
