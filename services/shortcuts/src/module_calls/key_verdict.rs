//! [`KeyVerdict`]: what the service says about a pair of keys for one action: the flags, the binding that has the keys, what the firmware does on them and the form that saves them.
//! The one rule for the keys of a capture (`capture_into`) and for keys that are asked about (`check_into`); it reads the bindings as they are now and changes nothing.
use crate::bindings::{Clash, KeyBindings};
use crate::core_lists::{key_bindings, key_source};
use crate::key_pair::KeyPair;
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::profiles::KEY_GROUP_BASE;
use dkrt_abi::stock_combo;
use dkrt_sdk::binding_keys;

/// A key of the pair is not on this device (`DK_SHORTCUT_CAPTURE_INACTIVE`).
pub const CAPTURE_INACTIVE: u8 = 1;
/// Another binding has the keys.
pub const CAPTURE_CLASH: u8 = 2;
/// The firmware of the device uses the keys; `stock_name` says for what.
pub const CAPTURE_STOCK: u8 = 4;

/// The hold key is a press key too (`DK_SHORTCUT_CHECK_SAME_KEY`). A capture never takes such keys.
pub const CHECK_SAME_KEY: u8 = 8;

/// The bytes of a stock name with its NUL.
pub(super) const STOCK_NAME_BYTES: usize = 16;

pub(super) struct KeyVerdict {
    /// `CAPTURE_*` and `CHECK_*` bits.
    pub(super) flags: u8,
    /// The binding that has the keys.
    pub(super) clash: Option<Clash>,
    /// Ended by NUL; empty when the firmware does nothing on the keys.
    pub(super) stock_name: [u8; STOCK_NAME_BYTES],
    /// The keys as `dk_bindings_rebind` takes them.
    pub(super) source: [u8; 4],
}

impl KeyVerdict {
    /// Whether `target` takes a key group and not one key: a binding it has is one. The one shape rule, for the keys a capture takes and the keys that are asked about.
    pub(super) fn takes_group<C: CoreApi>(core: &C, target: TargetId) -> bool {
        key_bindings(core, 0)
            .any(|row| row.target == target && binding_keys::is_group(key_source(row.source).1))
    }

    /// The verdict on `keys` as the keys of the action `target` (its module record + 1 and its id hash; 0 and 0 for no action) in the scope `scope`.
    pub(super) fn of<C: CoreApi>(
        core: &C,
        bindings: &KeyBindings,
        keys: KeyPair,
        target: (u8, u32),
        scope: u32,
    ) -> KeyVerdict {
        let profile = DeviceProfile::by_id(core.device_id());
        let check = bindings.check(profile.as_ref(), keys, target.0, target.1, scope);
        let mut verdict = KeyVerdict {
            flags: 0,
            clash: check.clash,
            stock_name: [0; STOCK_NAME_BYTES],
            source: source_of(profile.as_ref(), keys),
        };
        if keys.press().contains(u32::from(keys.hold())).is_some() {
            verdict.flags |= CHECK_SAME_KEY;
        }
        if check.inactive {
            verdict.flags |= CAPTURE_INACTIVE;
        }
        if check.clash.is_some() {
            verdict.flags |= CAPTURE_CLASH;
        }
        if let Some(name) = stock_combo::stock_action(core.device_id(), &keys) {
            verdict.flags |= CAPTURE_STOCK;
            // the last byte stays NUL
            for (to, from) in verdict.stock_name[..STOCK_NAME_BYTES - 1]
                .iter_mut()
                .zip(name.bytes())
            {
                *to = from;
            }
        }
        verdict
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
