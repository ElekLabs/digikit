//! The service contract suite (docs/plans/extension-model.md 3.5): one generic function, `contract::<S>(&Fixture)`, that every service crate runs in its own
//! `tests/contract.rs`. It proves the reload property of a service on the host: a module that is loaded, unloaded and loaded again leaves the service in the same
//! state, and the loads and unloads of one module do not touch another module's rows.
//!
//! `Lifecycle` runs a module the way the loader does (`loader/`, `complete`, `commit_services` and `stop_record`) over a `FakeCore`: the DSP reservation
//! (`dsp_admit`, `dsp_claim`), `module_begin`, the module's `init` (its builder calls), `module_commit` (the `PREPARE` and `WRITE` passes), the registry walker's
//! check, the `DECLARE` pass, the walker's apply (`apply`, then `apply_record` for each record), and the publication of the DSP rows. A refusal at any step gives the
//! services their `remove` and the DSP clear and release, as the loader's `fail` does; an unload does `dsp_clear`, `remove` and `dsp_release`. The registry walker's layout
//! check is `dkrt_abi::regcheck::check_layout`, the function the runtime's walker calls; the suite calls it with the kinds of the one service under test.
//!
//! A module that is loaded and unloaded must leave nothing: `leaves_no_residue` compares the whole state after "load `A`, unload `A`" with the state after "load `a2`, unload `a2`"
//! (`a2` has the keys of `A` and other content in every table the service fills), and compares the state after the unload with the state before the load: a memory
//! word, DSP state byte or setting that differs from the start is a leftover unless the fixture's `kept` or `kept_dsp` names it with the value it may hold.
//!
//! The call lists that stand for the shared fixtures (`tests/fixtures/modules`) are in each service's `tests/contract.rs`: they name the service's own `declared::*`, and this
//! crate cannot depend on a service.
use crate::driver::{Driver, Subject};
use crate::{FakeCore, SettleBacking};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::{
    DspState, Job, FX_DESC, FX_PARAMS, FX_PROCESS, FX_REC, FX_STATE, L2_BYTE_BASE,
    VOICE_CLEAR_BYTES, VOICE_ENTRY, VOICE_LATCH, VOICE_NOTE_ON, VOICE_STATE_BYTES, VOICE_TYPE,
    VOICE_V3, VOICE_V3_RANGES, VOICE_VOICES,
};
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::link::{Owner, Sequence};
use dkrt_abi::package::PackageId;
use dkrt_abi::record_mask::RecordMask;
use dkrt_abi::regcheck::check_layout;
use dkrt_abi::registry::each_record;
use dkrt_abi::service::{
    check_step, commit_phase, ApplyCtx, CheckCtx, Claim, Declare, ModuleCommitCtx, RecordSink,
    TableFault,
};
use dkrt_abi::REC_CEIL;
use dkrt_sdk::*;
use std::collections::{BTreeMap, BTreeSet};
use std::string::String;
use std::sync::{Mutex, MutexGuard};
use std::vec::Vec;

mod fixture;
mod guard;
mod init;
mod kinds;
mod leaves_nothing;
mod lifecycle;
mod module;
mod not_applicable;
mod outliving;
mod parked;
mod refusals;
mod reload;
mod rows;
mod settle;
mod snapshot;
mod suite;

use fixture::excuses_equal_loads;
pub use kinds::{check_writes_nothing, declares_its_kinds, validates_its_fixtures_records};
pub use leaves_nothing::{another_module_is_untouched, expect_small, leaves_no_residue};
pub use outliving::{unload_in_the_middle_of_its_work, Work};
pub use parked::{
    a_live_unload_and_load_keeps_the_numbers,
    a_reload_takes_over_the_parked_row_and_a_failed_one_leaves_the_gap_row,
    a_reload_that_ends_leaves_no_placeholder, parked_values_belong_to_the_module_and_kit_that_left,
};
pub use refusals::{
    a_refusal_during_apply_leaves_nothing, a_refused_commit_leaves_nothing,
    teardown_refusal_leaves_no_residue,
};
pub use reload::{reload_equivalence, reload_ten_times};
pub use settle::settle_over_the_live_set_changes_nothing;
use snapshot::Survivors;
pub use suite::{expect, profile};

pub use fixture::{Fixture, Late, ParkedKnobs, OWNER_PTR_TAG};
pub use guard::row_is_guarded;
pub use init::Init;
pub use lifecycle::{CheckRun, Lifecycle};
pub use module::{Dsp, Module};
pub use not_applicable::{not_applicable, take as take_not_applicable};
pub use rows::Rows;
pub use snapshot::Snapshot;
pub use suite::{assert_locked, cases, locked, run};

#[cfg(test)]
mod tests;
