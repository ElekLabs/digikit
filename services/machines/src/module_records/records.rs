//! The free [`validate`] that `patchkit-tools records --problems` calls, and the exports of the record side that the runtime and the tests name here. The `Records` part of the
//! owner `Machines` is `machines/records_part.rs`.
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::service::Problem;
use dkrt_svc_rows::RowTable;

pub use crate::module_report::module_info;
pub use crate::published::types_of;
pub use crate::registry::{mach_owner, param_first};

/// The rule for the parameter, machine, page and action records of one module (`validate::Acc`); a native page kind and a kind of another service are accepted.
/// `Records::validate` is this function, and a host tool that has no core (`patchkit-tools records --problems`) calls it directly.
pub fn validate(kind: u32, bodies: &[&[u8]], report: &mut dyn FnMut(Problem)) {
    crate::module_records::record_rules::records(kind, bodies, report)
}

/// Publish the machines of every module record for the MODULES reply, after a change of the machine rows.
pub fn publish<C: CoreApi>(core: &C, table: &RowTable) {
    crate::voices::voice_rows::vrows().publish(core, table)
}
