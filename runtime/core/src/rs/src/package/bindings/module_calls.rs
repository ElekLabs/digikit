//! `dk_bindings_rebind`, `dk_bindings_reset` and `dk_bindings_stores`: the list's verbs as a module calls them (`<dk/platform/bindings.h>`), served by the package. A result of
//! 0 or more is the stores that were written (`WrittenStores::bits`); a refusal is a status, and a refused call changes nothing but for `SaveRefusal::NotHere`. UI task only.

use super::{rebind, reset_keys, stores};
use crate::package::resident::state::on_other_task;
use dkrt_abi::binding::TargetId;
use dkrt_abi::save_refusal::SaveRefusal;
use dkrt_abi::settings_scope::Scope;
use dkrt_abi::written_stores::WrittenStores;
use dkrt_sdk::{E_CONTEXT, E_CONTRACT, E_RANGE};

fn status(change: Result<WrittenStores, SaveRefusal>) -> i32 {
    match change {
        Ok(written) => written.bits() as i32,
        Err(why) => why.status(),
    }
}

/// `dk_bindings_rebind`: give the action the keys `source` in `scope`.
///
/// # Safety
/// `source` is null or points at 4 bytes.
pub(crate) unsafe extern "C" fn dk_bindings_rebind(
    module: u32,
    action: u32,
    scope: u32,
    source: *const u8,
) -> i32 {
    if on_other_task() {
        return E_CONTEXT;
    }
    if source.is_null() {
        return E_RANGE;
    }
    let scope = match Scope::from_code(scope) {
        Ok(scope) => scope,
        Err(refused) => return refused.status(),
    };
    let keys = source.cast::<[u8; 4]>().read();
    // a hold key and a press key, each a big-endian half: keys without one of them would be saved and never fire
    if keys[..2] == [0; 2] || keys[2..] == [0; 2] {
        return E_CONTRACT;
    }
    status(rebind(TargetId::new(module, action), scope, keys))
}

/// `dk_bindings_reset`: give the action its module's keys again.
pub(crate) extern "C" fn dk_bindings_reset(module: u32, action: u32) -> i32 {
    if on_other_task() {
        return E_CONTEXT;
    }
    status(reset_keys(TargetId::new(module, action)))
}

/// `dk_bindings_stores`: the stores that can take a change, as bits; none from another task.
pub(crate) extern "C" fn dk_bindings_stores() -> u32 {
    if on_other_task() {
        return 0;
    }
    stores().bits()
}
