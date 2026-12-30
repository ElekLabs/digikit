//! `fx` service, the free [`validate`] that `patchkit-tools records --problems` calls. The `Records` part of the owner is in `fx/provider.rs`.
use dkrt_abi::service::Problem;

/// The rule for the effect records of one module (`declared::effects`); a kind other than the effect record is accepted. `Records::validate` is this function, and a host tool
/// that has no core (`patchkit-tools records --problems`) calls it directly.
pub fn validate(kind: u32, bodies: &[&[u8]], report: &mut dyn FnMut(Problem)) {
    crate::declared::effects(kind, bodies, report)
}