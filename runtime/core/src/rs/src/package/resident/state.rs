//! The resident state and the statics the package reads and writes through its views.
use super::table;
use dkrt_abi::module::ModuleEntry;
use dkrt_abi::runtime_state::PackageState;
use dkrt_abi::REC_CEIL;

/// `DKRT_STATE`.
#[inline(always)]
pub(crate) fn st() -> &'static mut PackageState {
    unsafe { &mut *table().views.state }
}

/// `DKRT_INDEX`: the entry of each module record (`records::ModuleIndex` writes it).
#[inline(always)]
pub(crate) fn index_slots() -> *mut [*mut ModuleEntry; REC_CEIL] {
    table().views.index
}

/// First-use setup of the runtime: once per boot.
#[inline(always)]
pub(crate) unsafe fn init_once() {
    (table().state.init_once)()
}
