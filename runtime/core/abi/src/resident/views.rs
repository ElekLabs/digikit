//! `Views`: pointers to the resident statics the package reads and writes. The resident core owns the statics (host tools peek them by symbol); the package holds the
//! pointers. The layout of what each pointer reaches is part of the major version of the table (`resident.rs`, "Shared views"): `PackageState` (with `LogEntry`),
//! `BootSummary` and the index of the module entries (`ModuleEntry`, in the package's arena blocks).
use super::boot_summary::BootSummary;
use crate::module::ModuleEntry;
use crate::runtime_state::PackageState;
use crate::REC_CEIL;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Views {
    /// `DKRT_STATE`.
    pub state: *mut PackageState,
    /// `DKRT_BOOT`.
    pub boot_info: *mut BootSummary,
    /// `DKRT_INDEX`: the entry of each module record, null where the module has none. The package writes it (`ModuleIndex`); the resident reads it after it checks the address and
    /// the magic.
    pub index: *mut [*mut ModuleEntry; REC_CEIL],
}

// The pointers name resident statics for the whole run of the system; the views are built once and only read.
unsafe impl Sync for Views {}
