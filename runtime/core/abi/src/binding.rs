//! The shapes of the bindings a service reads through `CoreApi` (`bindings_revision`, `bindings`, `actions`, `action`, `fire`; docs/plans/extensible-architecture.md 4.4): a target named by the
//! stable ids of its module and its item, a source as a kind and four bytes, and the rows the core copies out. All of them are plain data in C layout: the core copies them into the
//! caller's buffers and never hands out a pointer into a module.
use dkrt_sdk::module_owner::ModuleOwner;
use dkrt_sdk::shortcuts::{binding_source, ACTION_LABEL_BYTES};

/// The stable id of a module: the `name_hash` of its module id.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(transparent)]
pub struct ModuleId(pub u32);

/// The stable id of an item a module declares (an action today, a parameter later): the `name_hash` of its id in the module's table.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(transparent)]
pub struct ItemId(pub u32);

/// What a binding controls: an item of a module. It stays the same when the module is reloaded or comes back after being missing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(C)]
pub struct TargetId {
    pub module: ModuleId,
    pub item: ItemId,
}

impl TargetId {
    pub const fn new(module: u32, item: u32) -> TargetId {
        TargetId {
            module: ModuleId(module),
            item: ItemId(item),
        }
    }

    /// A knob of the device itself, by its item number (`parameter::DEVICE_KNOBS`).
    pub const fn device(item: u32) -> TargetId {
        TargetId::new(crate::parameter::DEVICE_KNOBS, item)
    }
}

/// The kind of a source (the `DK_SOURCE_*` of `<dk/platform/bindings.h>`): what the four bytes of a source mean. A kind that is not one of these is kept by the list and skipped by the
/// services.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SourceKind(pub u8);

impl SourceKind {
    pub const KEY: SourceKind = SourceKind(binding_source::KEY);
    pub const CC: SourceKind = SourceKind(binding_source::CC);
    pub const NRPN: SourceKind = SourceKind(binding_source::NRPN);
    pub const NOTE: SourceKind = SourceKind(binding_source::NOTE);
}

/// The layers a binding comes from, the value of `BindingRow::layer`. The project's choice wins over the choice for all projects, which wins over the module's default.
pub mod layer {
    /// The default the module declares.
    pub const MODULE_DEFAULT: u8 = 0;
    /// The user's choice for all projects (device scope).
    pub const ALL_PROJECTS: u8 = 1;
    /// The user's choice for the open project (project scope).
    pub const PROJECT: u8 = 2;
}

/// One binding as a service reads it: the four bytes of the source (for a key, `hold` and `press` as big-endian halves), the target, the loaded module that owns it and the layer
/// that decided it (`layer`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct BindingRow {
    pub source: [u8; 4],
    pub target: TargetId,
    pub owner: ModuleOwner,
    pub layer: u8,
}

impl BindingRow {
    /// A row to size a buffer with; `bindings` overwrites the rows it counts.
    pub const EMPTY: BindingRow = BindingRow {
        source: [0; 4],
        target: TargetId::new(0, 0),
        owner: match ModuleOwner::from_id(1) {
            Some(o) => o,
            None => unreachable!(),
        },
        layer: layer::MODULE_DEFAULT,
    };
}

/// One action as `CoreApi::actions` lists it: the target that names it, the loaded module that declares it, whether its keys are a key group (as the module's default binding says;
/// every key of the user's for it has the same shape), whether it takes a group and the device has none of the groups the module declares for it, the page it is for (0: global) and its label, NUL padded.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct ActionRow {
    pub target: TargetId,
    pub owner: ModuleOwner,
    pub group: bool,
    pub no_group: bool,
    pub scope: u32,
    pub label: [u8; ACTION_LABEL_BYTES],
}

impl ActionRow {
    /// A row to size a buffer with; `actions` overwrites the rows it counts.
    pub const EMPTY: ActionRow = ActionRow {
        target: TargetId::new(0, 0),
        owner: BindingRow::EMPTY.owner,
        group: false,
        no_group: false,
        scope: 0,
        label: [0; ACTION_LABEL_BYTES],
    };
}

/// What `CoreApi::action` tells of an action: the id of the page it is for (0: global) and its label, NUL padded. Every action is a trigger: a value goes through the parameter store (plan 4.4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct ActionInfo {
    pub scope: u32,
    pub label: [u8; ACTION_LABEL_BYTES],
}

impl ActionInfo {
    pub const EMPTY: ActionInfo = ActionInfo {
        scope: 0,
        label: [0; ACTION_LABEL_BYTES],
    };

    /// The label without its NUL padding.
    pub fn label(&self) -> &[u8] {
        let n = self
            .label
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(self.label.len());
        &self.label[..n]
    }
}
