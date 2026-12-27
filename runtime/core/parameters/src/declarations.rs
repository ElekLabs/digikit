//! [`Declarations`]: the parameters that the loaded modules declare with tables, as the store reads them: the one source of which parameters there are and what each is
//! called. Nothing is copied or kept: every question reads the entries again.
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::declared::{unit_kind, DeclaredParameter};
use dkrt_abi::mem::cstr_len;
use dkrt_abi::parameter::{
    ParameterInfo, ParameterPlace, ParameterRange, PARAMETER_NO_LFO, SCOPE_KIT, SCOPE_TRACK,
};
use dkrt_abi::provider::Status;
use dkrt_abi::PROVIDER_BASE;
use dkrt_sdk::declaration::PARAMETER_FLAG_NO_LFO;
use dkrt_sdk::{E_NOT_FOUND, OK};

/// What the system knows of the modules in its records (a record is named by its number + 1, the `owner`).
pub trait Declarations {
    /// Entry `index` of the parameter table of the module of `owner`, copied into `out`; false past the last, and for a record without a table.
    fn parameter(&self, owner: u8, index: u32, out: &mut DeclaredParameter) -> bool;
    /// The number of the module id of `owner`, a record with a table (`TargetId::module`).
    fn module(&self, owner: u8) -> u32;
}

/// The core's own reads are the declarations of the device.
impl<C: CoreApi> Declarations for C {
    fn parameter(&self, owner: u8, index: u32, out: &mut DeclaredParameter) -> bool {
        self.declared_parameter(owner, index, out) == OK
    }

    fn module(&self, owner: u8) -> u32 {
        // SAFETY: the owner of a record with a table is a loaded module, whose name is NUL-ended
        let name = unsafe {
            let name = self.module_name(owner);
            core::slice::from_raw_parts(name, cstr_len(name, 32))
        };
        dkheader::name_hash_bytes(name)
    }
}

/// The first parameter `stop` takes, over all records, each table in its order: the record, the place in its table and the id; its entry is left in `entry`. A setting of
/// a module (no machine or effect) is no parameter of this store yet.
pub(crate) fn walk(
    declarations: &impl Declarations,
    entry: &mut DeclaredParameter,
    mut stop: impl FnMut(TargetId) -> bool,
) -> Result<(u8, u32, TargetId), Status> {
    for owner in 1..=PROVIDER_BASE as u8 {
        let mut index = 0;
        while declarations.parameter(owner, index, entry) {
            if entry.unit_kind != unit_kind::SETTING {
                let id = TargetId::new(declarations.module(owner), entry.id);
                if stop(id) {
                    return Ok((owner, index, id));
                }
            }
            index += 1;
        }
    }
    Err(E_NOT_FOUND)
}

/// Where `id` stands, and in `info` what its module declares of it.
#[inline(never)]
pub fn locate(
    declarations: &impl Declarations,
    id: TargetId,
    info: &mut ParameterInfo,
) -> Result<ParameterPlace, Status> {
    let mut entry = DeclaredParameter::EMPTY;
    let (owner, at, _) = walk(declarations, &mut entry, |t| t == id)?;
    let (kind, unit) = (entry.unit_kind, entry.unit);
    info.label = entry.label;
    info.short_label = entry.short_label;
    info.range = ParameterRange {
        min: entry.min,
        max: entry.max,
        def: entry.def,
    };
    info.scope = if kind == unit_kind::EFFECT {
        SCOPE_KIT
    } else {
        SCOPE_TRACK
    };
    info.flags = if u32::from(entry.flags) & PARAMETER_FLAG_NO_LFO != 0 {
        PARAMETER_NO_LFO
    } else {
        0
    };
    let (mut in_unit, mut in_kind, mut index) = (0, 0, 0);
    while declarations.parameter(owner, index, &mut entry) {
        if entry.unit_kind == kind {
            let same = entry.unit == unit && index < at;
            in_unit += u16::from(same);
            in_kind += u16::from(same || entry.unit < unit);
        }
        index += 1;
    }
    Ok(ParameterPlace {
        owner,
        unit_kind: kind as u8,
        unit: unit as u16,
        in_unit,
        in_kind,
    })
}

#[cfg(test)]
pub(crate) mod fake;
#[cfg(test)]
mod tests;
