//! What the MODULES reply reads, published as one table: the machines of each module record (`publish` writes it from the machine rows and from the voice rows its caller gives,
//! `module_report::module_info` and `describe` read it), its reset for the host tests (`reset`), and the machine types the rows of a module record hold (`types_of`).
use crate::registry::{mach_owners, MAX_MACH};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_ROWS;
use dkrt_abi::shared::Shared;
use dkrt_abi::REC_MAX;
use dkrt_svc_rows::RowTable;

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
/// preempt the task that claims, parks or frees rows, so it never reads the owners of the machine rows, the voice rows and the profile one field after another (a claim in between
/// would give a mix of two states). Whoever changes these (the claim and release of voice rows, `Voices::clear`, the fill and the removal of a machine row, the host tests that stand for
/// them) calls `publish` when its change is complete; `module_info` copies one entry in one section.
pub(crate) static VIEW: Shared<[View; REC_MAX]> = Shared::new([NO_VIEW; REC_MAX]);

/// Forget what `publish` made known (the reset of a host test; the service starts with nothing published). No task runs meanwhile.
#[cfg(any(test, feature = "test-support"))]
pub fn reset() {
    // SAFETY: a host test calls it between runs; no task runs meanwhile
    unsafe { VIEW.set_unmasked([NO_VIEW; REC_MAX]) };
}

/// What the voice rows and the machine rows say of module record `owner` (1 ..) now: read in the task that changes them, with no section held.
fn read_live<C: CoreApi>(
    core: &C,
    table: &RowTable,
    row_owner: &[u8; MAX_ROWS],
    row_type: &[u32; MAX_ROWS],
    mod_rows: &[u32; REC_MAX],
    owner: u8,
) -> View {
    let mut types = [0u8; MAX_MACH];
    let mut nt = types_of(core, table, owner, &mut types);
    let mut r = 0;
    while r < MAX_ROWS {
        if row_owner[r] == owner && row_type[r] < 256 && nt < MAX_MACH {
            let t = row_type[r] as u8;
            let mut dup = false;
            let mut j = 0;
            while j < nt {
                dup |= types[j] == t;
                j += 1;
            }
            if !dup {
                types[nt] = t;
                nt += 1;
            }
        }
        r += 1;
    }
    View {
        rows: mod_rows[owner as usize - 1],
        nt: nt as u8,
        types,
    }
}

/// Publish the machines of every module record for `Describe`: the state is read outside a section, then copied in one (`VIEW`). Call it when a change of the machine rows or
/// voice rows is complete.
pub(crate) fn publish<C: CoreApi>(
    core: &C,
    table: &RowTable,
    row_owner: &[u8; MAX_ROWS],
    row_type: &[u32; MAX_ROWS],
    mod_rows: &[u32; REC_MAX],
) {
    let mut now = [NO_VIEW; REC_MAX];
    let mut o = 1;
    while o <= REC_MAX {
        now[o - 1] = read_live(core, table, row_owner, row_type, mod_rows, o as u8);
        o += 1;
    }
    VIEW.with(core, |v| *v = now);
}

/// The machine type numbers of the machine rows `owner` filled (at most 8), in type order; returns how many.
pub fn types_of<C: CoreApi>(
    core: &C,
    table: &RowTable,
    owner: u8,
    out: &mut [u8; MAX_MACH],
) -> usize {
    // A device without a profile has no run-time types (as check_types refuses them): none, not the stock types from 0.
    let Some(first) = crate::profile(core).map(|p| p.dyn_type_first) else {
        return 0;
    };
    let owners = mach_owners(core, table);
    let mut n = 0;
    let mut k = 0;
    while k < MAX_MACH {
        if owners[k] == owner && n < MAX_MACH {
            out[n] = (first + k as u32) as u8;
            n += 1;
        }
        k += 1;
    }
    n
}
