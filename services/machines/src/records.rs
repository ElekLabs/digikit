//! The free [`validate`] that `patchkit-tools records --problems` calls, and the exports of the record side that the runtime and the tests name here. The `Records` part of the
//! owner `Machines` is `machines/records_part.rs`.
use dkrt_abi::service::Problem;

pub use crate::modules::{module_info, publish, types_of};
pub use crate::registry::{mach_owner, param_first};

/// The rule for the parameter, machine, page and action records of one module (`validate::Acc`); a native page kind and a kind of another service are accepted.
/// `Records::validate` is this function, and a host tool that has no core (`patchkit-tools records --problems`) calls it directly.
pub fn validate(kind: u32, bodies: &[&[u8]], report: &mut dyn FnMut(Problem)) {
    crate::validate::records(kind, bodies, report)
}
