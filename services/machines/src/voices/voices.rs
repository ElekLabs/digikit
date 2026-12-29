//! `Voices`: what the DSP plays for the machines. It owns the voice rows and the declared ranges of each machine's words; what it does with the rows is in `dsp/`
//! (check, make room, claim, the publication words, release, clear, park, free). It holds no type number: a method that needs one takes `&TypeNumbers`.
use crate::voices::voice_ranges::VoiceRanges;
use crate::voices::voice_rows::VoiceRows;
use dkrt_abi::core_api::CoreApi;
use dkrt_svc_rows::RowTable;

pub struct Voices {
    pub(super) rows: VoiceRows,
    ranges: VoiceRanges,
}

impl Voices {
    /// Every row free and no range declared.
    pub fn new() -> Voices {
        Voices {
            rows: VoiceRows::new(),
            ranges: VoiceRanges::new(),
        }
    }

    /// `new` in place, over zero bytes: the rows are not built on the task's stack.
    ///
    /// # Safety
    /// `at` points to zero bytes of a `Voices`.
    #[inline(always)]
    pub(crate) unsafe fn init_in(at: *mut Voices) {
        VoiceRows::init_in(core::ptr::addr_of_mut!((*at).rows));
        core::ptr::addr_of_mut!((*at).ranges).write(VoiceRanges::new());
    }

    /// The voice rows (read only).
    pub fn rows(&self) -> &VoiceRows {
        &self.rows
    }

    /// The voice rows, for a host test to seed (`VoiceRows::load`).
    #[cfg(any(test, feature = "test-support"))]
    pub fn rows_mut(&mut self) -> &mut VoiceRows {
        &mut self.rows
    }

    /// Keep the ranges machine `key` reads its words in, for the install of its voice on the peer CPU.
    #[inline(always)]
    pub(crate) fn set_ranges(&mut self, key: u32, ranges: [(i32, i32); 8]) {
        self.ranges.set(key, ranges);
    }

    /// The ranges of machine `key`, if a commit declared it.
    #[cfg(any(feature = "peer-audio", test))]
    pub(crate) fn ranges(&self, key: u32) -> Option<[(i32, i32); 8]> {
        self.ranges.ranges(key)
    }

    /// Publish the machines of every module record for the MODULES reply: call it when a change of the machine rows or of the voice rows is complete.
    #[inline(always)]
    pub fn publish<C: CoreApi>(&self, core: &C, types: &RowTable) {
        self.rows.publish(core, types);
    }
}

impl Default for Voices {
    fn default() -> Voices {
        Voices::new()
    }
}

#[cfg(test)]
mod tests;
