//! `shortcuts` service, the `Command` part: the changes a resident page asks of the service (docs/plans/shortcuts.md 9.2, b.1). They run on the owner. Rebinding and resetting are the
//! binding list's, not the service's; the service takes keys, so its commands are the capture of the next chord.
//!
//! - `C_CAPTURE_NEXT` `[owner u8, 3 reserved, action u32 BE]`: the next chord the panel completes is taken for that action instead of fired (`Capture`). Repeating it keeps the capture that waits.
//!   `E_NOT_FOUND` for a module or action that is not loaded or that no key can fire, `E_CONTEXT` when no module page is on top (a capture belongs to the page that starts it, and ends when that page is
//!   no longer on top); the capture is then as it was. The result is read with `Q_CAPTURE`.
//! - `C_CANCEL_CAPTURE` (no request): end the capture and forget its result.
use crate::chords::CaptureTarget;
use crate::shortcuts::Shortcuts;
use crate::subscription::KeyRoutine;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::query_list::Q_OWN;
use dkrt_abi::provider::{Command, Status};
use dkrt_sdk::{E_CONTEXT, E_CONTRACT, E_NOT_FOUND};

/// Take the next chord for an action.
pub const C_CAPTURE_NEXT: u32 = Q_OWN;
/// End the capture.
pub const C_CANCEL_CAPTURE: u32 = Q_OWN + 1;
/// Bytes of the request of `C_CAPTURE_NEXT`.
pub const CAPTURE_NEXT_REQUEST_BYTES: usize = 8;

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
                let target = self.capture_target(owner, action).ok_or(E_NOT_FOUND)?;
                let page = R::top_page(core).ok_or(E_CONTEXT)?;
                self.chords_mut().capture_next(target, &page);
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
    /// What a capture for the action `action` of module `owner` needs to know: that a key can fire it, and whether its keys are a group, as its declaration says (so the chord's press is the device's key group).
    fn capture_target(&self, owner: u8, action: u32) -> Option<CaptureTarget> {
        let found = self
            .actions()
            .find(owner, action)
            .filter(|a| a.is_trigger())?;
        Some(CaptureTarget {
            owner,
            action,
            group: found.is_group(),
        })
    }
}
