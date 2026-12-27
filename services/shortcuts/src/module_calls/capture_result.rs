//! [`CaptureResult`] (`dk_shortcut_capture`): where the capture stands and the chord it took, with the checks the service makes on it, read when asked (the checks are made on the
//! bindings as they are now, not when the chord was pressed).
use super::{on_ui_task, sized};
use crate::key_pair::KeyPair;
use crate::shortcuts::Shortcuts;
use crate::subscription::KeyRoutine;
use dkrt_abi::binding::ActionInfo;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::profiles::KEY_GROUP_BASE;
use dkrt_abi::provider::Status;
use dkrt_abi::stock_combo;
use dkrt_sdk::OK;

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
            let profile = DeviceProfile::by_id(core.device_id());
            let check = self.bindings().check(
                profile.as_ref(),
                keys,
                target.owner,
                target.target.item.0,
                scope,
            );
            result.hold = keys.hold().into();
            result.press = keys.press().first().into();
            result.press_count = keys.press().count();
            result.source = source_of(profile.as_ref(), keys);
            if check.inactive {
                result.flags |= CAPTURE_INACTIVE;
            }
            if check.clash.is_some() {
                result.flags |= CAPTURE_CLASH;
            }
            if let Some(name) = stock_combo::stock_action(core.device_id(), &keys) {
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

/// The source of a key binding for `keys`: the hold key and the press key, or for a range the key group of the device that has it.
fn source_of(profile: Option<&DeviceProfile>, keys: KeyPair) -> [u8; 4] {
    let range = keys.press();
    let group = profile.filter(|_| range.count() > 1).and_then(|p| {
        p.key_groups
            .iter()
            .position(|g| g.first == range.first() && g.count == range.count())
    });
    let press = group.map_or(u32::from(range.first()), |i| KEY_GROUP_BASE + 1 + i as u32);
    let (h, p) = (
        u16::from(keys.hold()).to_be_bytes(),
        (press as u16).to_be_bytes(),
    );
    [h[0], h[1], p[0], p[1]]
}
