//! Running the actions that the MIDI task asked for, in the UI task and outside the service's owner: an action may call the service.
use crate::mappings::{Mappings, SLOTS};
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::CoreApi;

/// Run them: a press and its release, once for each mapping however often its source came since the last pass. A mapping that died since its message has no request
/// any more ([`Mappings::set_live`]), so what runs is what the message saw.
pub fn run_actions<C: CoreApi>(mappings: &Mappings, core: &C) {
    let mut slot = 0;
    while slot < SLOTS {
        if mappings.presses().take(slot) && mappings.live(slot) != 0 {
            let target = mappings.record(slot).param;
            core.fire(target, 0, true);
            core.fire(target, 0, false);
        }
        slot += 1;
    }
}

/// Set the settings of modules that values wait for, each to the latest one.
pub fn run_values(mappings: &Mappings, mut set: impl FnMut(TargetId, i32)) {
    let mut slot = 0;
    while slot < SLOTS {
        if let Some(raw) = mappings.values().take(slot) {
            if mappings.live(slot) != 0 {
                set(mappings.record(slot).param, raw);
            }
        }
        slot += 1;
    }
}
