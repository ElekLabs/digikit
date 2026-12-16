//! `Action`: one action of a loaded module, as the module declares it in `dk_module_actions` (`sdk/include/dk/platform/actions.h`): its id, label and kind from the header table, and
//! the callbacks the module's own entry holds.
use dkheader::{action_kind, ActionItem, ACTION_LABEL_BYTES};
use dkrt_abi::module_callback::ModuleCallback;

/// One action of module `owner`. A trigger has `on` and may have `off`; a value has a range and no callback a service can run yet (its `set` takes a value, and a
/// `ModuleCallback` passes the index only). `owner` 0 is a free entry; all-zero bytes are one.
#[derive(Clone, Copy)]
pub struct Action {
    owner: u8,
    kind: u16,
    id: u32,
    min: i32,
    max: i32,
    /// NUL padded.
    label: [u8; ACTION_LABEL_BYTES],
    on: Option<ModuleCallback>,
    off: Option<ModuleCallback>,
}

impl Action {
    /// A free entry.
    pub const fn free() -> Action {
        Action {
            owner: 0,
            kind: 0,
            id: 0,
            min: 0,
            max: 0,
            label: [0; ACTION_LABEL_BYTES],
            on: None,
            off: None,
        }
    }

    /// The action of `item` that module `owner` declares, with the callbacks its entry holds.
    pub fn of(
        owner: u8,
        item: &ActionItem,
        on: Option<ModuleCallback>,
        off: Option<ModuleCallback>,
    ) -> Action {
        let mut label = [0u8; ACTION_LABEL_BYTES];
        label[..item.label().len()].copy_from_slice(item.label().as_bytes());
        Action {
            owner,
            kind: item.kind(),
            id: item.id(),
            min: item.min(),
            max: item.max(),
            label,
            on,
            off,
        }
    }

    /// The module the action belongs to (record index + 1; 0: a free entry).
    pub fn owner(&self) -> u8 {
        self.owner
    }

    /// The hash of the action's id.
    pub fn id(&self) -> u32 {
        self.id
    }

    /// The text a list shows, NUL padded.
    pub fn label(&self) -> [u8; ACTION_LABEL_BYTES] {
        self.label
    }

    /// Does the action fire (`on`, `off`) rather than take a value?
    pub fn is_trigger(&self) -> bool {
        self.kind == action_kind::TRIGGER
    }

    /// The least and greatest value of a value action.
    pub fn range(&self) -> (i32, i32) {
        (self.min, self.max)
    }

    pub fn on(&self) -> Option<ModuleCallback> {
        self.on
    }

    pub fn off(&self) -> Option<ModuleCallback> {
        self.off
    }
}
