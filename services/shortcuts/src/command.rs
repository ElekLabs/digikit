//! `shortcuts` service, the `Command` part: the changes a resident page asks of the service (docs/plans/shortcuts.md 9.2, b.1). They run on the owner. Rebinding and resetting are the
//! binding list's, not the service's; the service takes keys, so its commands are the capture of the next chord.
//!
//! - `C_CAPTURE_NEXT` `[owner u8, 3 reserved, action u32 BE]`: the next chord the panel completes is taken for that action instead of fired (`Capture`). Repeating it keeps the capture that waits.
//!   `E_NOT_FOUND` for a module or action that is not loaded or that no key can fire, `E_CONTEXT` when no module page is on top (a capture belongs to the page that starts it, and ends when that page is
//!   no longer on top); the capture is then as it was. The result is read with `Q_CAPTURE`.
//! - `C_CANCEL_CAPTURE` (no request): end the capture and forget its result.
use crate::chords::CaptureTarget;
use crate::core_lists::{actions, key_bindings, key_source};
use crate::page::TopPage;
use crate::shortcuts::Shortcuts;
use crate::subscription::KeyRoutine;
use dkrt_abi::binding::ActionRow;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::profiles::KEY_GROUP_BASE;
use dkrt_abi::provider::{Command, Status};
use dkrt_sdk::{E_CONTEXT, E_CONTRACT, E_NOT_FOUND};

pub use dkrt_abi::provider::shortcuts_wire::{
    CAPTURE_NEXT_REQUEST_BYTES, C_CANCEL_CAPTURE, C_CAPTURE_NEXT,
};

impl<C: CoreApi, R: KeyRoutine> Command<C> for Shortcuts<R> {
    fn command(
        &mut self,
        core: &C,
        op: u32,
        req: &[u8],
        _reply: &mut [u8],
    ) -> Result<usize, Status> {
        match op {
            C_CAPTURE_NEXT => {
                let b = req.get(..CAPTURE_NEXT_REQUEST_BYTES).ok_or(E_CONTRACT)?;
                let (owner, action) = (b[0], u32::from_be_bytes([b[4], b[5], b[6], b[7]]));
                let found = actions(core, 0)
                    .find(|a| a.owner.id() == owner && a.target.item.0 == action)
                    .ok_or(E_NOT_FOUND)?;
                let page = R::top_page(core).ok_or(E_CONTEXT)?;
                self.begin_capture(core, &found, &page);
                Ok(0)
            }
            C_CANCEL_CAPTURE => {
                self.chords_mut().cancel_capture();
                Ok(0)
            }
            _ => Err(E_NOT_FOUND),
        }
    }
}

impl<R: KeyRoutine> Shortcuts<R> {
    /// Take the next chord for the listed action `found`, for the page `page` that is on top: what the capture needs to know is that the module declares it, the load of its file,
    /// and whether its keys are a group, as its declared binding says (so the chord's press is the device's key group). Repeating it keeps the capture that waits.
    pub(crate) fn begin_capture<C: CoreApi>(
        &mut self,
        core: &C,
        found: &ActionRow,
        page: &TopPage,
    ) {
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
