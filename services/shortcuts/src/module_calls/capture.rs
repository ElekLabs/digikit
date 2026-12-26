//! `dk_shortcuts_capture` and `dk_shortcuts_capture_cancel`. A capture is for the module whose page is on top: the module that runs now (`CoreApi::current_source`, which core/ui
//! sets for a view's callbacks) must own that page.
use super::on_ui_task;
use crate::core_lists::actions;
use crate::shortcuts::Shortcuts;
use crate::subscription::KeyRoutine;
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;
use dkrt_sdk::{E_CONTEXT, E_NOT_FOUND};

impl<R: KeyRoutine> Shortcuts<R> {
    /// Take the next chord for `target`, for the page of the calling module. A refusal (`E_NOT_FOUND`: no loaded module declares it; `E_CONTEXT`: another task, or the calling
    /// module's page is not on top) leaves the capture as it was; a repeat keeps the capture that waits.
    pub fn capture_by_module<C: CoreApi>(
        &mut self,
        core: &C,
        target: TargetId,
    ) -> Result<(), Status> {
        on_ui_task(core)?;
        let found = actions(core, 0)
            .find(|a| a.target == target)
            .ok_or(E_NOT_FOUND)?;
        let caller = core.current_source();
        let page = R::top_page(core)
            .filter(|page| caller != 0 && page.owner() == caller)
            .ok_or(E_CONTEXT)?;
        self.begin_capture(core, &found, &page);
        Ok(())
    }

    /// End the capture and forget its result. Nothing is done from another task.
    pub fn cancel_by_module<C: CoreApi>(&mut self, core: &C) {
        if on_ui_task(core).is_ok() {
            self.chords_mut().cancel_capture();
        }
    }
}
