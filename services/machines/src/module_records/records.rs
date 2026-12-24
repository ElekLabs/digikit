//! The free [`validate`] that `patchkit-tools records --problems` calls. The `Records` part of the owner `Machines` is `machines/records_part.rs`.
use dkrt_abi::service::Problem;

/// The rule for the parameter, machine, page and action records of one module (`record_rules::Acc`); a native page kind and a kind of another service are accepted.
/// `Records::validate` is this function, and a host tool that has no core (`patchkit-tools records --problems`) calls it directly.
pub fn validate(kind: u32, bodies: &[&[u8]], report: &mut dyn FnMut(Problem)) {
    crate::module_records::record_rules::records(kind, bodies, report)
}
