//! [`KnobRows`]: what the parameter stores of the services that own knob rows do alike (docs/design/parameter-access.md). A service says which declared parameter stands in
//! each of its rows; the ids, the search and the labels come from the module's declaration tables, asked of the core each time. Nothing is kept here.
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::declared::{DeclaredParameter, PARAMETER_LABEL, PARAMETER_SHORT};
use dkrt_abi::mem::cstr_len;
use dkrt_abi::parameter::{ParameterInfo, Row, LABEL_BYTES, PARAMETER_NO_LFO, SHORT_LABEL_BYTES};
use dkrt_sdk::declaration::PARAMETER_FLAG_NO_LFO;
use dkrt_sdk::OK;

const _: () = assert!(PARAMETER_LABEL == LABEL_BYTES && PARAMETER_SHORT == SHORT_LABEL_BYTES);

/// The knob of a row, as a place in its module's parameter table: the `nth` parameter of the units `units` of `unit_kind`, counted unit by unit in table order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Knob {
    /// The module: record index + 1.
    pub owner: u8,
    /// A `declared::unit_kind`.
    pub unit_kind: u32,
    pub first_unit: u32,
    pub units: u32,
    pub nth: u32,
}

/// The rows of a service that hold the knobs of modules. A service says `knob`; the rest follows.
pub trait KnobRows<C: CoreApi> {
    /// The rows that may hold a knob.
    const ROWS: u32;

    /// The knob in row `row`; `None` for a row without one.
    fn knob(&self, core: &C, row: u32) -> Option<Knob>;

    /// The knob of `row` and its entry of the table; `None` for a row without one, or a module that no longer gives the entry.
    #[inline(never)]
    fn declared(&self, core: &C, row: u32, out: &mut DeclaredParameter) -> Option<Knob> {
        let knob = self.knob(core, row)?;
        let mut left = knob.nth;
        for unit in knob.first_unit..knob.first_unit + knob.units {
            let mut index = 0;
            while core.declared_parameter(knob.owner, index, out) == OK {
                if out.is_of(knob.unit_kind, unit) {
                    if left == 0 {
                        return Some(knob);
                    }
                    left -= 1;
                }
                index += 1;
            }
        }
        None
    }

    /// The row of the parameter `id`.
    fn row_of(&self, core: &C, id: TargetId) -> Option<Row> {
        let mut entry = DeclaredParameter::EMPTY;
        for row in 0..Self::ROWS {
            // the module first: the tables of the others are not read
            let ours = self
                .knob(core, row)
                .is_some_and(|k| module_hash(core, k.owner) == id.module.0);
            if ours && self.declared(core, row, &mut entry).is_some() && entry.id == id.item.0 {
                return Some(Row(row));
            }
        }
        None
    }

    /// The id of the `index`th row that holds a knob.
    fn nth_id(&self, core: &C, mut index: u32) -> Option<TargetId> {
        for row in 0..Self::ROWS {
            if self.knob(core, row).is_none() {
                continue;
            }
            if index == 0 {
                let mut entry = DeclaredParameter::EMPTY;
                let knob = self.declared(core, row, &mut entry)?;
                return Some(TargetId::new(module_hash(core, knob.owner), entry.id));
            }
            index -= 1;
        }
        None
    }

    /// The labels and flags of the declared entry of `row`, with the range the service's row holds and `def`, or without one the declared default inside that range, for a
    /// parameter of `scope`. All zero (a scope the write gate refuses) for a row without one.
    fn knob_info(
        &self,
        core: &C,
        row: u32,
        scope: u8,
        (min, max): (i32, i32),
        def: Option<i32>,
    ) -> ParameterInfo {
        let mut info = ParameterInfo::EMPTY;
        let mut entry = DeclaredParameter::EMPTY;
        if self.declared(core, row, &mut entry).is_some() {
            info.label = entry.label;
            info.short_label = entry.short_label;
            info.min = min;
            info.max = max;
            info.def = def.unwrap_or_else(|| entry.def.max(min).min(max));
            info.scope = scope;
            if u32::from(entry.flags) & PARAMETER_FLAG_NO_LFO != 0 {
                info.flags = PARAMETER_NO_LFO;
            }
        }
        info
    }
}

/// The hash of the module id of record `owner - 1`, as a `TargetId` names the module.
fn module_hash<C: CoreApi>(core: &C, owner: u8) -> u32 {
    // SAFETY: the owner of a leased row is a loaded module, whose name is NUL-ended
    let name = unsafe {
        let name = core.module_name(owner);
        core::slice::from_raw_parts(name, cstr_len(name, 32))
    };
    dkheader::name_hash_bytes(name)
}
