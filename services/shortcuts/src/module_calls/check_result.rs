//! `dk_shortcuts_check`: what recording finds out about keys, for keys that are given. It records nothing and changes nothing.
use super::key_verdict::{KeyVerdict, STOCK_NAME_BYTES};
use super::{on_ui_task, sized};
use crate::core_lists::actions;
use crate::shortcuts::Shortcuts;
use crate::subscription::KeyRoutine;
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::provider::Status;
use dkrt_sdk::binding_keys::{self, KeyFault};
use dkrt_sdk::{E_CONTRACT, E_NOT_FOUND};

/// `dk_shortcut_check`: the C struct of `<dk/platform/shortcuts.h>`, which checks the same layout.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckResult {
    pub size: u32,
    pub flags: u8,
    pub press_count: u8,
    pub press: u16,
    pub clash_module: u32,
    pub clash_action: u32,
    pub source: [u8; 4],
    pub stock_name: [u8; STOCK_NAME_BYTES],
}

const _: () = assert!(core::mem::size_of::<CheckResult>() == 36);

impl<R: KeyRoutine> Shortcuts<R> {
    /// Write what `hold` and `press` would be as the keys of the action `target` to `out`. A target of 0 and 0 is no action: the keys alone, against every binding.
    ///
    /// # Safety
    /// `out` is null or points at the caller's struct (it may be unaligned).
    pub unsafe fn check_into<C: CoreApi>(
        &self,
        core: &C,
        target: TargetId,
        hold: u32,
        press: u32,
        out: *mut CheckResult,
    ) -> Result<(), Status> {
        on_ui_task(core)?;
        sized(out)?;
        // with no action there is no shape to keep to
        let (owner, scope, group) = if target == TargetId::new(0, 0) {
            (0, 0, None)
        } else {
            let found = actions(core, 0)
                .find(|a| a.target == target)
                .ok_or(E_NOT_FOUND)?;
            (found.owner.id(), found.scope, Some(found.group))
        };
        // the rule of `dk_bindings_rebind`: a hold key and a press key or key group
        let number = |v: u32| u16::try_from(v).map_err(|_| E_CONTRACT);
        let (hold, press) = (number(hold)?, number(press)?);
        // a hold key that is the press key is no error: the verdict says it
        let fault = binding_keys::check(hold, press).err();
        if hold == 0 || fault.is_some_and(|f| f != KeyFault::Same) {
            return Err(E_CONTRACT);
        }
        // the shape of the action's keys, as its module declares it: a group or one key
        if group.is_some_and(|group| binding_keys::is_group(press) != group) {
            return Err(E_CONTRACT);
        }
        let profile = DeviceProfile::by_id(core.device_id());
        let keys = self.bindings().declared(profile.as_ref(), hold, press);
        let verdict = KeyVerdict::of(core, self.bindings(), keys, (owner, target.item.0), scope);
        let holder = verdict.clash.and_then(|clash| {
            actions(core, 0)
                .find(|a| a.owner.id() == clash.owner && a.target.item.0 == clash.action)
        });
        out.write_unaligned(CheckResult {
            size: core::mem::size_of::<CheckResult>() as u32,
            flags: verdict.flags,
            press_count: keys.press().count(),
            press: keys.press().first().into(),
            clash_module: holder.map_or(0, |a| a.target.module.0),
            clash_action: holder.map_or(0, |a| a.target.item.0),
            source: verdict.source,
            stock_name: verdict.stock_name,
        });
        Ok(())
    }
}
