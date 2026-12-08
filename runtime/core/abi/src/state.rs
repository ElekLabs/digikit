//! The state of each module of the boot selection (docs/plans/runtime-and-services.md section 8, item R11), defined once.
//!
//! ```text
//! SELECTED -> PLANNED or REFUSED(reason)      the boot plan (`plan`)
//! PLANNED  -> INIT                            the loader starts the module
//! INIT     -> ACTIVE                          loaded, no DSP part
//! INIT     -> DSP_LOADING -> ACTIVE           the ColdFire part is live, the DSP part follows
//! INIT or DSP_LOADING -> FAILED(reason)       the load or the DSP part failed
//! ACTIVE or DSP_LOADING -> FAILED(E_MISSING)  a service it needs was taken down after the boot hook (its DSP part failed)
//! SELECTED -> SKIPPED                         safe mode loads nothing
//! ```
//!
//! The states and their numbers are `[load.state]` of `sdk/sdk.toml`. A module's row (`BootRow`, `state/boot_row.rs`) holds the state with the transitions: one that does
//! not start from the state it needs does nothing and answers `false`, so a late or repeated call cannot move a module backwards. The reason of REFUSED and FAILED is
//! the module's load status (`BootRow::result`); REFUSED also keeps the planner's detail words (`Reason::detail`). "DSP ready" as a call to the module is not part of this (R12).
//!
//! The boot loop keeps its rows in `BootRows` while the modules' records do not exist yet; once they do, a row is part of the module's `ModuleEntry`, and an index with no
//! entry has the row `LoadsView` gives it. `loads_v2` and `loads_v3` write the `LOADS` reply (`[protocol.commands]`); the layout is pure so a host test pins it.
use dkrt_sdk::*;

mod boot_row;
mod boot_rows;
mod loads;

pub use boot_row::{leaf_of, name_of, path_leaf, BootRow};
pub use boot_rows::BootRows;
pub use loads::{loads_v2, loads_v3, LoadsView};

/// Bytes of a module's file name in `LOADS` (the part of its path after the last `/`, NUL padded; at most `NAME_LEN - 1` characters).
pub const NAME_LEN: usize = 28;
/// Version byte of the `LOADS` reply this crate writes.
pub const LOADS_VERSION: u8 = 2;
/// Bytes of one module in the version 2 reply: `i32 result`, `u8 state`, 3 zero bytes, `u32 detail[2]`, `needs[NEEDS_LEN]`, `name[NAME_LEN]`.
pub const LOADS_ENTRY: usize = 4 + 4 + 8 + NEEDS_LEN + NAME_LEN;
/// Bytes of the reply for `n` modules (the version, the count, the entries).
pub const fn loads_len(n: usize) -> usize {
    2 + LOADS_ENTRY * n
}
/// Version byte of the paged `LOADS` reply (capability `PAGED_LISTS`): `u8 version`, `u8 total`, `u8 start`, `u8 n`, then the entries of version 2.
pub const LOADS_PAGED_VERSION: u8 = 3;
/// Bytes before the entries of the paged reply.
pub const LOADS_PAGED_HEAD: usize = 4;
// the counts of the paged reply are bytes
const _: () = assert!(BOOT_ROWS <= u8::MAX as usize);

/// The state a finished load attempt leaves a module in, from its load status alone: `OK` is ACTIVE, `LOADING` is DSP_LOADING, `E_SAFE_MODE` is SKIPPED, any
/// other code is FAILED. REFUSED is not here: it is the planner's verdict (a code such as `E_CONTRACT` or `E_MISSING` is a refusal when the planner says it
/// and a failure when the loader does).
pub fn classify(code: i32) -> u8 {
    if code == OK {
        STATE_ACTIVE
    } else if code == LOADING {
        STATE_DSP_LOADING
    } else if code == E_SAFE_MODE {
        STATE_SKIPPED
    } else {
        STATE_FAILED
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_maps_each_load_code_to_one_state() {
        use crate::plan::Reason;
        assert_eq!(classify(OK), STATE_ACTIVE);
        assert_eq!(classify(LOADING), STATE_DSP_LOADING);
        assert_eq!(classify(E_SAFE_MODE), STATE_SKIPPED);
        // every other code of `[load.status]` is a failure of a started load
        for code in [
            E_NOT_FOUND,
            E_FORMAT,
            E_SHA,
            E_IMPORT,
            E_NOMEM,
            E_INIT,
            E_LOADED,
            E_DECL_ID,
            E_DECL_USES,
            E_FX_ID_DUP,
            E_DSP_FORMAT,
            E_DSP_DEVICE,
            E_CONTRACT,
            E_MISSING,
        ] {
            assert_eq!(classify(code), STATE_FAILED, "{code}");
        }
        // the plan's codes are a refusal only through the planner
        for r in [
            Reason::NeedMissing(1),
            Reason::NeedVersion,
            Reason::UnownedKind(1, 1),
            Reason::Short(1, 1),
            Reason::DuplicateKey(1, 2),
        ] {
            assert_eq!(classify(r.code()), STATE_FAILED);
        }
    }
}
