//! [`CaptureResult`] (`dk_shortcut_capture`): where the capture stands and the chord it took.
use super::{on_ui_task, sized};
use crate::capture_now::CaptureNow;
use crate::shortcuts::Shortcuts;
use crate::subscription::KeyRoutine;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;
use dkrt_abi::stock_combo;

/// A key of the chord is not on this device (`DK_SHORTCUT_CAPTURE_INACTIVE`).
pub const CAPTURE_INACTIVE: u8 = 1;
/// Another binding has the keys.
pub const CAPTURE_CLASH: u8 = 2;
/// The firmware of the device uses the keys; `stock_name` says for what.
pub const CAPTURE_STOCK: u8 = 4;

/// The bytes of a stock name with its NUL.
const STOCK_NAME_BYTES: usize = 16;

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
        let now = CaptureNow::of(core, self);
        let mut result = CaptureResult {
            size: core::mem::size_of::<CaptureResult>() as u32,
            phase: now.phase as u8,
            flags: 0,
            press_count: 0,
            pad: 0,
            hold: 0,
            press: 0,
            source: [0; 4],
            stock_name: [0; STOCK_NAME_BYTES],
        };
        if let Some(chord) = now.chord {
            result.hold = chord.keys.hold().into();
            result.press = chord.keys.press().first().into();
            result.press_count = chord.keys.press().count();
            result.source = chord.source;
            if chord.check.inactive {
                result.flags |= CAPTURE_INACTIVE;
            }
            if chord.check.clash.is_some() {
                result.flags |= CAPTURE_CLASH;
            }
            if let Some(name) = stock_combo::stock_action(core.device_id(), &chord.keys) {
                result.flags |= CAPTURE_STOCK;
                // the last byte stays NUL
                for (to, from) in result.stock_name[..STOCK_NAME_BYTES - 1]
                    .iter_mut()
                    .zip(name.bytes())
                {
                    *to = from;
                }
            }
        }
        out.write_unaligned(result);
        Ok(())
    }
}
