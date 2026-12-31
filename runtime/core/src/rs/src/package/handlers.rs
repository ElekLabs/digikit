//! Interface B of docs/ARCHITECTURE.md: what the core calls on a service, and only what the service declared.
//!
//! A service is a provider: the core keeps one table of the rows of the loaded service files (`provider_rows.rs`, in the room `gen_services.rs` gives it) and walks it through
//! `ServiceTable`: a row is the service's name hash, its record kinds and its part tables over an owner object; no `dyn`. The core names no service outside the table.
//!
//! What a service declares:
//! - record kinds of the `register` section (the records part: kind and length from sdk.toml), and their `check`, `apply` and `remove` (the registry walker calls them);
//! - the DSP section parts it owns: `dsp_check_*`, `dsp_admit`, `dsp_claim`, `dsp_release`, `dsp_clear`, `dsp_row_step`
//!   (the DSP loader in `dsp/mod.rs` keeps the area, the row table and the state machine);
//! - capacity counts (`cap`, per capacity kind), the module behind a fault site (`attribute`);
//! - `on_loaded` (every row of a module is in the DSP).
pub use dkrt_abi::service::*;

/// The table over the runtime's own core.
pub type ServiceTable = dkrt_abi::service::ServiceTable;

/// The services in the order the core calls them: the rows of the loaded service files (`provider_rows.rs`).
pub fn services() -> ServiceTable {
    #[cfg(test)]
    crate::package::provider_rows::test_machines();
    crate::package::provider_rows::table()
}

/// Host tests only: what the runtime's own tests of the record path take from the service crates (the type numbers of the machines service for the module being loaded, its
/// row as a loaded service file has it, the shapes of the lfo service, the shortcuts service).
#[cfg(test)]
pub(crate) mod test_seams {
    /// The shortcuts service as the assembly test of the bindings drives it, over the real directory.
    pub(crate) use dkrt_abi::shared::Shared;
    pub(crate) use dkrt_svc_lfo::shape::{MAX_SHAPES, SAMPLES};
    pub(crate) use dkrt_svc_lfo::shape_table::{shape, used};
    /// The room (and so the load scratch bytes) the machines service gives a module with a header table.
    pub(crate) use dkrt_svc_machines::declared::CollectionSize;
    pub(crate) use dkrt_svc_shortcuts::{
        chords::KeyMode,
        module_calls::{CaptureResult, CheckResult, Entry, MARK_CHANGED},
        page::{OnTop, TopPage},
        shortcuts::Shortcuts,
        subscription::KeyRoutine,
    };
    pub(crate) fn machines_row() -> crate::package::provider_rows::RowSource<'static> {
        crate::package::handlers::dks_decls::machines_source()
    }
    /// The type numbers the boot's `settle` gives the machines `keys` of the module at selection index `at` (none with `&[]`): the machines service plans them over a selection of
    /// that module, as it does at the boot, and `resolve` answers from the plan.
    pub(crate) fn plan_machine_types(keys: &[u32], at: u32) {
        use dkrt_sdk::records::{KIND_MACHINE, SERVICE_MACHINE};
        use dkrt_test_support::{FakeCore, SettleBacking};
        let mut core = FakeCore::new();
        core.device = dkrt_abi::profiles::DT2.id;
        let mut backing = SettleBacking::new();
        let mut selection = backing.ctx();
        if !keys.is_empty() {
            selection.count = at as usize + 1;
        }
        for key in keys {
            selection.add_key(at as usize, SERVICE_MACHINE, KIND_MACHINE, *key);
        }
        crate::package::handlers::dks_decls::machines_start();
        // the plan goes through the owner: it holds the one reference to the table of the numbers
        dkrt_svc_machines_dks::DK_SVC_OWNER
            .with(|m| dkrt_abi::provider::Provider::<FakeCore>::settle(m, &core, &selection))
            .expect("the machines owner is idle");
    }
}

/// The length of a record of the local `kind` of `service`; `E_FORMAT`-worthy kinds are `None`. For the builder lowering (`collect`).
pub fn len(service: u32, kind: u32) -> Option<u32> {
    services().len(service, kind)
}

/// Whether the local `kind` of `service` is generic, as the loaded service declares it (`dk_record_add` takes only these); no generic kind is named in the runtime.
pub fn is_generic(service: u32, kind: u32) -> bool {
    services().is_generic(service, kind)
}

#[cfg(test)]
pub(crate) mod dks_decls;
#[cfg(test)]
pub(crate) mod fx_fixture;
#[cfg(test)]
pub(crate) mod lfo_tests;
#[cfg(test)]
pub(crate) mod machines_fixture;
#[cfg(test)]
pub(crate) mod tests;
