//! The entries of a module's declaration (docs/design/parameter-table.md) as a service reads them through `CoreApi` (`declared_machine`, `declared_effect`, `declared_parameter`,
//! `declared_page`). The system package reads the module's tables and checks them once, at the load, so a service gets finished values and reads no table. All of them are plain
//! data in C layout: the core copies one entry into the caller's value, the texts too (NUL padded), and never hands out a pointer to a table. A glyph and a function are
//! addresses inside the module's image (0: none), checked to lie there.
//!
//! An entry is named by its place in its table, from 0; the counts come with the module's commit (`ModuleCommitCtx::declared`). The order of the parameter table is the order
//! of the DSP words. `id` is the `name_hash` of the entry's id, the `ItemId` of the module's item.
use dkrt_sdk::declaration as layout;

/// The `unit` of a setting of the module, and the `above` of a parameter that stays above no other.
pub const NONE: u32 = u32::MAX;

/// The bytes of each text, the NUL included.
pub const MACHINE_LABEL: usize = layout::MACHINE_LABEL_BYTES as usize;
pub const MACHINE_SHORT: usize = layout::MACHINE_SHORT_BYTES as usize;
pub const EFFECT_LABEL: usize = layout::EFFECT_LABEL_BYTES as usize;
pub const EFFECT_SHORT: usize = layout::EFFECT_SHORT_BYTES as usize;
/// A parameter of an effect has shorter texts (`effect_param_label_bytes`); it is held in the same fields.
pub const PARAMETER_LABEL: usize = layout::MACHINE_PARAM_LABEL_BYTES as usize;
pub const PARAMETER_SHORT: usize = layout::MACHINE_PARAM_SHORT_BYTES as usize;
pub const PAGE_LABEL: usize = layout::PAGE_LABEL_BYTES as usize;
pub const PAGE_BINDS: usize = layout::PAGE_BINDS as usize;

/// How many entries each table of a module has; all 0 for a module that declares nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(C)]
pub struct DeclaredCounts {
    pub machines: u16,
    pub effects: u16,
    pub parameters: u16,
    pub pages: u16,
}

/// The table an entry is read from, as the import `dkc_declared` takes it.
pub mod kind {
    pub const MACHINE: u32 = 0;
    pub const EFFECT: u32 = 1;
    pub const PARAMETER: u32 = 2;
    pub const PAGE: u32 = 3;
}

/// What a parameter belongs to (`DeclaredParameter::unit_kind`).
pub mod unit_kind {
    /// A setting of the module: no machine or effect.
    pub const SETTING: u32 = 0;
    pub const MACHINE: u32 = 1;
    pub const EFFECT: u32 = 2;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct DeclaredMachine {
    pub id: u32,
    pub label: [u8; MACHINE_LABEL],
    pub short_label: [u8; MACHINE_SHORT],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct DeclaredEffect {
    pub id: u32,
    /// `DK_ROUTE_*`; 0: no route declared, the master only.
    pub routes: u32,
    /// One of `routes`, or 0: the master.
    pub route_def: u32,
    /// The default of the MIX knob; it counts only with `DK_EFFECT_MIX_SET` in `flags`.
    pub mix_def: u32,
    pub flags: u32,
    pub label: [u8; EFFECT_LABEL],
    pub short_label: [u8; EFFECT_SHORT],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct DeclaredParameter {
    pub id: u32,
    /// A `unit_kind`, and the place of the machine or effect in its table (`NONE` for a setting).
    pub unit_kind: u32,
    pub unit: u32,
    pub min: i32,
    pub max: i32,
    pub def: i32,
    pub feel: u16,
    pub flags: u16,
    pub role: u8,
    pub display: u8,
    pub scope: u8,
    /// `dsp_min`, `dsp_max` and `dsp_def` of an effect's knob, as the bits of an `f32`. A knob of a machine has none: there these are `offered`, `retired` and the
    /// place in the parameter table of the list it `depends` on (`NONE`); all 0 from a system package that does not read them.
    pub dsp: [u32; 3],
    /// The place in the parameter table of the earlier parameter of the same unit that this one stays above, or `NONE`.
    pub above: u32,
    pub min_gap: u32,
    pub glyph: u32,
    pub on_click: u32,
    /// The module's own pointer, handed back to `on_click`.
    pub arg: u32,
    pub label: [u8; PARAMETER_LABEL],
    pub short_label: [u8; PARAMETER_SHORT],
}

/// What one encoder of a page holds: a `DK_BIND_*` kind and its index. The index of `DK_BIND_PARAM` is a place in the parameter table, of a parameter of the page's machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(C)]
pub struct DeclaredBind {
    pub kind: u8,
    pub index: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct DeclaredPage {
    /// The place of its machine in the machine table.
    pub machine: u32,
    pub flags: u32,
    pub draw: u32,
    pub input: u32,
    /// The module's own pointer, handed back to `draw` and `input`.
    pub arg: u32,
    pub binds: [DeclaredBind; PAGE_BINDS],
    pub label: [u8; PAGE_LABEL],
    pub short_label: [u8; PAGE_LABEL],
}

impl DeclaredMachine {
    /// A value to read an entry into.
    pub const EMPTY: DeclaredMachine = DeclaredMachine {
        id: 0,
        label: [0; MACHINE_LABEL],
        short_label: [0; MACHINE_SHORT],
    };
}

impl DeclaredEffect {
    /// A value to read an entry into.
    pub const EMPTY: DeclaredEffect = DeclaredEffect {
        id: 0,
        routes: 0,
        route_def: 0,
        mix_def: 0,
        flags: 0,
        label: [0; EFFECT_LABEL],
        short_label: [0; EFFECT_SHORT],
    };
}

impl DeclaredParameter {
    /// Is this a parameter of the machine or effect (`kind`, a `unit_kind`) at place `unit` of its table?
    pub fn is_of(&self, kind: u32, unit: u32) -> bool {
        self.unit_kind == kind && self.unit == unit
    }

    /// The offered options of a machine's list (`DK_OFFERED`), 0 for none. Only a knob of a machine has them: in an effect's knob these bits are `dsp_min`.
    pub fn offered(&self) -> u32 {
        if self.unit_kind == unit_kind::MACHINE {
            self.dsp[0]
        } else {
            0
        }
    }

    /// A value to read an entry into.
    pub const EMPTY: DeclaredParameter = DeclaredParameter {
        id: 0,
        unit_kind: unit_kind::SETTING,
        unit: NONE,
        min: 0,
        max: 0,
        def: 0,
        feel: 0,
        flags: 0,
        role: 0,
        display: 0,
        scope: 0,
        dsp: [0; 3],
        above: NONE,
        min_gap: 0,
        glyph: 0,
        on_click: 0,
        arg: 0,
        label: [0; PARAMETER_LABEL],
        short_label: [0; PARAMETER_SHORT],
    };
}

impl DeclaredPage {
    /// A value to read an entry into.
    pub const EMPTY: DeclaredPage = DeclaredPage {
        machine: 0,
        flags: 0,
        draw: 0,
        input: 0,
        arg: 0,
        binds: [DeclaredBind { kind: 0, index: 0 }; PAGE_BINDS],
        label: [0; PAGE_LABEL],
        short_label: [0; PAGE_LABEL],
    };
}

/// A text of an entry without its NUL padding.
pub fn text(field: &[u8]) -> &[u8] {
    let n = field.iter().position(|&b| b == 0).unwrap_or(field.len());
    &field[..n]
}
