//! `Action`: one action of a loaded module, as the module declares it in `dk_module_actions` (`sdk/include/dk/platform/actions.h`): its id, label, kind and range, and
//! the callbacks, all read from the module's own entry.
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_sdk::shortcuts::{action_kind, ACTION_LABEL_BYTES};

/// One action of module `owner`. A trigger has `on` and may have `off`; a value has a range and no callback a service can run yet (its `set` takes a value, and a
/// `ModuleCallback` passes the index only). `owner` 0 is a free entry; all-zero bytes are one.
#[derive(Clone, Copy)]
pub struct Action {
    owner: u8,
    kind: u32,
    id: u32,
    /// The hash of the id of the page the action is for; 0 for a global action.
    scope: u32,
    min: i32,
    max: i32,
    /// NUL padded.
    label: [u8; ACTION_LABEL_BYTES],
    on: Option<ModuleCallback>,
    off: Option<ModuleCallback>,
    /// The action's default binding is a key group (its press is one of the device's key groups); false with no default binding.
    group: bool,
}

impl Action {
    /// A free entry.
    pub const fn free() -> Action {
        Action {
            owner: 0,
            kind: 0,
            id: 0,
            scope: 0,
            min: 0,
            max: 0,
            label: [0; ACTION_LABEL_BYTES],
            on: None,
            off: None,
            group: false,
        }
    }

    /// The action module `owner` declares, as it read the fields from the module's entry: the hash of the id, the label (at most `ACTION_LABEL_BYTES - 1` bytes), the kind, the
    /// range (`min`, `max`) and the callbacks its entry holds.
    pub fn of(
        owner: u8,
        id: u32,
        label: &[u8],
        kind: u32,
        range: (i32, i32),
        on: Option<ModuleCallback>,
        off: Option<ModuleCallback>,
    ) -> Action {
        let mut text = [0u8; ACTION_LABEL_BYTES];
        text[..label.len()].copy_from_slice(label);
        Action {
            owner,
            kind,
            id,
            scope: 0,
            min: range.0,
            max: range.1,
            label: text,
            on,
            off,
            group: false,
        }
    }

    /// The action's default key binding is a key group: the chord that is captured for it presses a group.
    pub fn grouped(mut self) -> Action {
        self.group = true;
        self
    }

    /// Whether the keys of the action are a group, as its declaration says (not as it is bound now).
    pub fn is_group(&self) -> bool {
        self.group
    }

    /// The action is for the page whose id hashes to `scope` (the module's own page: a page is named by its owner and its id). 0 is global.
    pub fn scoped(mut self, scope: u32) -> Action {
        self.scope = scope;
        self
    }

    /// The hash of the id of the page the action is for; 0 for a global action.
    pub fn scope(&self) -> u32 {
        self.scope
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

    /// The kind of the action (`action_kind`: a trigger or a value).
    pub fn kind(&self) -> u32 {
        self.kind
    }

    /// Does the action fire (`on`, `off`) rather than take a value?
    pub fn is_trigger(&self) -> bool {
        self.kind == u32::from(action_kind::TRIGGER)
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
