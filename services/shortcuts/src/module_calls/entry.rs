//! [`Entry`]: one listed action as a module reads it (`dk_shortcut_entry`).
use crate::listing::Listed;
use dkrt_abi::binding::layer;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::shortcuts_wire::{FLAG_CLASHED, FLAG_INACTIVE, FLAG_NO_ROOM};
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

/// The bytes of the module id, with its NUL.
pub const MODULE_BYTES: usize = 32;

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
    pub module_id: [u8; MODULE_BYTES],
}

const _: () = assert!(core::mem::size_of::<Entry>() == 76);

impl Entry {
    /// The row `row` of the list, on the device of `core`.
    pub(super) fn of<C: CoreApi>(core: &C, row: &Listed) -> Entry {
        let keys = row.keys;
        // a row with no keys has `KeyPair::none()`, whose count is 0
        let bound = keys.press().count() != 0;
        let mut marks = 0;
        for (flag, mark) in [
            (FLAG_CLASHED, MARK_CLASH),
            (FLAG_INACTIVE, MARK_INACTIVE),
            (FLAG_NO_ROOM, MARK_NO_ROOM),
        ] {
            if row.flags & flag != 0 {
                marks |= mark;
            }
        }
        if row.action.scope != 0 {
            marks |= MARK_PAGE_ONLY;
        }
        if row.layer != layer::MODULE_DEFAULT {
            marks |= MARK_CHANGED;
        }
        if bound && stock_combo::stock_action(core.device_id(), &keys).is_some() {
            marks |= MARK_STOCK;
        }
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
            module_id: module_id(core, row.action.owner.id()),
        }
    }
}

/// The id of the module `owner`, NUL padded.
fn module_id<C: CoreApi>(core: &C, owner: u8) -> [u8; MODULE_BYTES] {
    let mut id = [0; MODULE_BYTES];
    // SAFETY: the NUL-ended id of the record of a listed action, which stays while the module is loaded.
    unsafe {
        let name = core.module_name(owner);
        if !name.is_null() {
            let len = dkrt_abi::mem::cstr_len(name, MODULE_BYTES - 1);
            id[..len].copy_from_slice(core::slice::from_raw_parts(name, len));
        }
    }
    id
}
