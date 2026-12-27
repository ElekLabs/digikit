//! `dk_shortcuts_capture` and `dk_shortcuts_capture_cancel`. A capture is for the module whose page is on top: the module that runs now (`CoreApi::current_source`, which core/ui
//! sets for a view's callbacks) must own that page. Only that module reads the capture (`capture_into`) and ends it.
use super::on_ui_task;
use crate::chords::CaptureTarget;
use crate::core_lists::{actions, key_bindings, key_source};
use crate::page::TopPage;
use crate::shortcuts::Shortcuts;
use crate::subscription::KeyRoutine;
use dkrt_abi::binding::{ActionRow, TargetId};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::profiles::KEY_GROUP_BASE;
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

    /// End the capture and forget its result. Nothing is done from another task, or for a module that did not start it.
    pub fn cancel_by_module<C: CoreApi>(&mut self, core: &C) {
        if on_ui_task(core).is_ok() && self.caller_owns_capture(core).is_ok() {
            self.chords_mut().cancel_capture();
        }
    }

    /// `Ok` when no capture is in progress or kept, or it is the calling module's; else `E_CONTEXT`.
    pub(super) fn caller_owns_capture<C: CoreApi>(&self, core: &C) -> Result<(), Status> {
        match self.chords().capture().owner() {
            Some(owner) if owner != core.current_source() => Err(E_CONTEXT),
            _ => Ok(()),
        }
    }

    /// Take the next chord for the listed action `found`, for the page `page` that is on top: what the capture needs to know is that the module declares it, the load of its file,
    /// and whether its keys are a group, as its declared binding says (so the chord's press is the device's key group). Repeating it keeps the capture that waits.
    fn begin_capture<C: CoreApi>(&mut self, core: &C, found: &ActionRow, page: &TopPage) {
        let owner = found.owner.id();
        let group = key_bindings(core, 0).any(|row| {
            row.target == found.target && u32::from(key_source(row.source).1) > KEY_GROUP_BASE
        });
        let target = CaptureTarget {
            owner,
            generation: core.load_generation(owner),
            target: found.target,
            group,
        };
        self.chords_mut().capture_next(target, page);
    }
}
