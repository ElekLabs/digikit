//! The panel keys held while a parameter row is edited: the mode keys that make the stock page refuse a write, and the step keys that make a turn a p-lock.
use dkrt_abi::core_api::CoreApi;

/// The logical keys that `param_set` refuses to write under (the stock parameter page tests them before it writes).
const MODE_KEYS: [u32; 3] = [
    dkrt_sdk::keys::TRK,
    dkrt_sdk::keys::FUNC,
    dkrt_sdk::keys::PAGE,
];

/// What the firmware says is held: `down` asks it for a key id. The ids are the device profile's (`DeviceProfile::key_code`); a key the device lacks is 0 and never held, and a
/// device without a profile holds none.
pub struct HeldKeys<'a, C: CoreApi, D: Fn(u32) -> bool> {
    core: &'a C,
    down: D,
}

impl<'a, C: CoreApi, D: Fn(u32) -> bool> HeldKeys<'a, C, D> {
    pub fn new(core: &'a C, down: D) -> Self {
        HeldKeys { core, down }
    }

    fn any(&self, keys: impl Iterator<Item = u32>) -> bool {
        let Some(p) = crate::device::device_profile::profile(self.core) else {
            return false;
        };
        keys.map(|k| p.key_code(k))
            .any(|id| id != 0 && (self.down)(id))
    }

    /// Any mode key (TRK, FUNC, PAGE) is held.
    pub fn holds_mode(&self) -> bool {
        self.any(MODE_KEYS.iter().copied())
    }

    /// Any step key (TRIG1 to TRIG16) is held: a turn is then a p-lock of that step, which the stock page records.
    pub fn holds_step(&self) -> bool {
        self.any(dkrt_sdk::keys::TRIG1..=dkrt_sdk::keys::TRIG16)
    }

    /// The turn of a module row belongs to the stock page: it refuses the write under a mode key and records a p-lock under a step key.
    pub fn leaves_turn_to_stock(&self) -> bool {
        self.holds_mode() || self.holds_step()
    }
}
