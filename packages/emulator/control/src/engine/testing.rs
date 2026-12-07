//! Test-only access to the engine's state, for tests of the plumbing that need the engine in a particular state.

use super::*;

impl Engine {
    pub(crate) fn job_mut(&mut self) -> &mut Option<Job> {
        &mut self.job
    }
    pub(crate) fn epoch_mut(&mut self) -> &mut u64 {
        &mut self.epoch
    }
    pub(crate) fn loaded_mut(&mut self) -> &mut Option<Loaded> {
        &mut self.loaded
    }
    pub(crate) fn runtime_mut(&mut self) -> &mut Option<Runtime> {
        &mut self.runtime
    }
    pub(crate) fn reset_ram_mut(&mut self) -> &mut Option<Vec<u8>> {
        &mut self.reset_ram
    }
    pub(crate) fn reset_overlay_mut(&mut self) -> &mut Option<Vec<emmc_card::CardOverlaySector>> {
        &mut self.reset_overlay
    }
    pub(crate) fn reset_pending_mut(&mut self) -> &mut bool {
        &mut self.reset_pending
    }
    pub(crate) fn boot_resets_mut(&mut self) -> &mut u32 {
        &mut self.boot_resets
    }
    pub(crate) fn mode_mut(&mut self) -> &mut Mode {
        &mut self.mode
    }
    pub(crate) fn flash_boot_mut(&mut self) -> &mut Option<FlashBoot> {
        &mut self.flash_boot
    }
    pub(crate) fn dsp_mut(&mut self) -> &mut bool {
        &mut self.dsp
    }

    /// A job of `kind` that no runtime backs.
    pub(crate) fn start_test_job(&mut self, kind: JobKind, label: &'static str) -> Ticket {
        self.start_job(kind, None, json!({}), label)
    }
}
