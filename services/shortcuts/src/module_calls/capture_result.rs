//! [`CaptureResult`] (`dk_shortcut_capture`): where the capture stands and the chord it took, with the checks the service makes on it, read when asked (the checks are made on the
//! bindings as they are now, not when the chord was pressed).
use super::key_verdict::{KeyVerdict, STOCK_NAME_BYTES};
use super::{on_ui_task, sized};
use crate::shortcuts::Shortcuts;
use crate::subscription::KeyRoutine;
use dkrt_abi::binding::ActionInfo;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;
use dkrt_sdk::OK;

/// `dk_shortcut_capture`: the C struct of `<dk/platform/shortcuts.h>`, which checks the same layout.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaptureResult {
    pub size: u32,
    pub phase: u8,
    pub flags: u8,
    pub press_count: u8,
    pub pad: u8,
    pub hold: u16,
    pub press: u16,
    pub source: [u8; 4],
    pub stock_name: [u8; STOCK_NAME_BYTES],
}

const _: () = assert!(core::mem::size_of::<CaptureResult>() == 32);

impl<R: KeyRoutine> Shortcuts<R> {
    /// Write the capture as it is now to `out`.
    ///
    /// # Safety
    /// `out` is null or points at the caller's struct (it may be unaligned).
    pub unsafe fn capture_into<C: CoreApi>(
        &self,
        core: &C,
        out: *mut CaptureResult,
    ) -> Result<(), Status> {
        on_ui_task(core)?;
        sized(out)?;
        self.caller_owns_capture(core)?;
        let capture = self.chords().capture();
        let mut result = CaptureResult {
            size: core::mem::size_of::<CaptureResult>() as u32,
            phase: capture.phase() as u8,
            flags: 0,
            press_count: 0,
            pad: 0,
            hold: 0,
            press: 0,
            source: [0; 4],
            stock_name: [0; STOCK_NAME_BYTES],
        };
        if let Some((keys, target)) = capture.keys().zip(capture.target()) {
            let mut info = ActionInfo::EMPTY;
            // an action that is gone has no scope to clash in; the capture ends at the next rebuild
            let scope = match core.action(target.target, &mut info) {
                OK => info.scope,
                _ => 0,
            };
            let verdict = KeyVerdict::of(
                core,
                self.bindings(),
                keys,
                (target.owner, target.target.item.0),
                scope,
            );
            result.hold = keys.hold().into();
            result.press = keys.press().first().into();
            result.press_count = keys.press().count();
            result.source = verdict.source;
            result.flags = verdict.flags;
            result.stock_name = verdict.stock_name;
        }
        out.write_unaligned(result);
        Ok(())
    }
}
