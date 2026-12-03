//! The mode keys that refuse a parameter write.
use dkrt_abi::core_api::CoreApi;

/// The logical keys that `param_set` refuses to write under (the stock parameter page tests them before it writes).
const MODE_KEYS: [u32; 3] = [
    dkrt_sdk::keys::TRK,
    dkrt_sdk::keys::FUNC,
    dkrt_sdk::keys::PAGE,
];

/// Any mode key of the device is held: `down` asks the firmware for a key id. The ids are the device profile's (`DeviceProfile::key_code`); a key the device lacks is 0 and never
/// held, and a device without a profile holds none.
pub fn mode_key_held<C: CoreApi>(core: &C, down: impl Fn(u32) -> bool) -> bool {
    let Some(p) = crate::device_profile::profile(core) else {
        return false;
    };
    MODE_KEYS
        .iter()
        .map(|&k| p.key_code(k))
        .any(|id| id != 0 && down(id))
}
