//! What the MODULES reply reads, published as one table: the machines of each module record (`modules::publish` writes it, `modules::module_info` and `describe` read it), and its reset
//! for the host tests (`rows::reset`).
use crate::registry::MAX_MACH;
use dkrt_abi::shared::Shared;
use dkrt_abi::REC_MAX;

/// What `Describe` reads of one module record: its voice rows (mask), its number of machine types and the types. Copied in one masked section.
#[derive(Clone, Copy)]
pub(crate) struct View {
    pub(crate) rows: u32,
    pub(crate) nt: u8,
    pub(crate) types: [u8; MAX_MACH],
}

pub(crate) const NO_VIEW: View = View {
    rows: 0,
    nt: 0,
    types: [0; MAX_MACH],
};

/// The machine rows, the voice rows and the types they hold, for each module record, published as one table. `Describe` runs on the MODULES command handler's task and may
/// preempt the task that claims, parks or frees rows, so it never reads the owners of the machine rows, `DKRT_VROWS` and the profile one field after another (a claim in between
/// would give a mix of two states). Whoever changes these (the claim and release of voice rows, `clear_rows`, the fill and the removal of a machine row, the host tests that stand for
/// them) calls `publish` when its change is complete; `module_info` copies one entry in one section.
pub(crate) static VIEW: Shared<[View; REC_MAX]> = Shared::new([NO_VIEW; REC_MAX]);

/// Forget what `modules::publish` made known (the reset of a host test; the service starts with nothing published). No task runs meanwhile.
pub(crate) fn reset() {
    // SAFETY: a host test calls it between runs; no task runs meanwhile
    unsafe { VIEW.set_unmasked([NO_VIEW; REC_MAX]) };
}
