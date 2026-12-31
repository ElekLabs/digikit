//! [`Entry`]: one listed action as a module reads it (`dk_shortcut_entry`).
use super::listing::Listed;
use dkrt_abi::binding::layer;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::module_label::{module_label, MODULE_LABEL_BYTES};
use dkrt_abi::stock_combo;
use dkrt_sdk::shortcuts::ACTION_LABEL_BYTES;

/// Another binding has the keys, so this one does nothing (`DK_SHORTCUT_CLASH`).
pub const MARK_CLASH: u8 = 1;
/// A key of the binding is not on this device.
pub const MARK_INACTIVE: u8 = 2;
/// The table of the shortcuts has no room for the binding.
pub const MARK_NO_ROOM: u8 = 4;
/// The action works only on its page.
pub const MARK_PAGE_ONLY: u8 = 8;
/// The user chose the keys.
pub const MARK_CHANGED: u8 = 16;
/// The firmware of the device uses the keys too.
pub const MARK_STOCK: u8 = 32;
/// The action takes a key group, not one key (`ActionRow::group`).
pub const MARK_GROUP: u8 = 64;
/// The device does not have the key group of the action, so no keys can be given to it.
pub const MARK_NO_GROUP: u8 = 128;

/// The bytes of a module's name, with its NUL.
pub const MODULE_BYTES: usize = MODULE_LABEL_BYTES;

/// `dk_shortcut_entry`: the C struct of `<dk/platform/shortcuts.h>`, which checks the same layout.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub size: u32,
    pub module: u32,
    pub action: u32,
    pub hold: u16,
    pub press: u16,
    pub press_count: u8,
    pub marks: u8,
    pub pad: [u8; 2],
    pub label: [u8; ACTION_LABEL_BYTES],
    pub module_name: [u8; MODULE_BYTES],
}

const _: () = assert!(core::mem::size_of::<Entry>() == 76);

impl Entry {
    /// The row `row` of the list, on the device of `core`.
    pub(super) fn of<C: CoreApi>(core: &C, row: &Listed) -> Entry {
        let keys = row.keys;
        // a row with no keys has `KeyPair::none()`, whose count is 0
        let bound = keys.press().count() != 0;
        let mut marks = row.marks;
        if row.action.scope != 0 {
            marks |= MARK_PAGE_ONLY;
        }
        if row.layer != layer::MODULE_DEFAULT {
            marks |= MARK_CHANGED;
        }
        if row.action.group {
            marks |= MARK_GROUP;
        }
        if row.action.no_group {
            marks |= MARK_NO_GROUP;
        }
        if bound && stock_combo::stock_action(core.device_id(), &keys).is_some() {
            marks |= MARK_STOCK;
        }
        let mut module_name = [0; MODULE_BYTES];
        module_label(core, row.action.owner.id(), &mut module_name);
        Entry {
            size: core::mem::size_of::<Entry>() as u32,
            module: row.action.target.module.0,
            action: row.action.target.item.0,
            hold: keys.hold().into(),
            press: keys.press().first().into(),
            press_count: keys.press().count(),
            marks,
            pad: [0; 2],
            label: row.action.label,
            module_name,
        }
    }
}
