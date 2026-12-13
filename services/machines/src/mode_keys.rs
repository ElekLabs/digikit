//! The keys that change what a turn of a parameter row means: the mode keys that refuse a write, and the step keys that make it a p-lock.
use dkrt_abi::core_api::CoreApi;

/// The logical keys that `param_set` refuses to write under (the stock parameter page tests them before it writes).
const MODE_KEYS: [u32; 3] = [
    dkrt_sdk::keys::TRK,
    dkrt_sdk::keys::FUNC,
    dkrt_sdk::keys::PAGE,
];

/// Any of `keys` (logical) is held: `down` asks the firmware for a key id. The ids are the device profile's (`DeviceProfile::key_code`); a key the device lacks is 0 and never
/// held, and a device without a profile holds none.
fn any_held<C: CoreApi>(
    core: &C,
    keys: impl Iterator<Item = u32>,
    down: impl Fn(u32) -> bool,
) -> bool {
    let Some(p) = crate::device_profile::profile(core) else {
        return false;
    };
    keys.map(|k| p.key_code(k)).any(|id| id != 0 && down(id))
}

/// Any mode key of the device is held.
pub fn mode_key_held<C: CoreApi>(core: &C, down: impl Fn(u32) -> bool) -> bool {
    any_held(core, MODE_KEYS.iter().copied(), down)
}

/// Any step key (TRIG1 to TRIG16) of the device is held: a turn is then a p-lock of that step, which the stock page records and the service must leave to it.
pub fn step_key_held<C: CoreApi>(core: &C, down: impl Fn(u32) -> bool) -> bool {
    any_held(core, dkrt_sdk::keys::TRIG1..=dkrt_sdk::keys::TRIG16, down)
}
