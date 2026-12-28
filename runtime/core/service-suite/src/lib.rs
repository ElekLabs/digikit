//! The shared suite of a service. A service writes `service_contract!(Fixture)` in `tests/contract.rs` and a [`ServiceFixture`] in `tests/fixture/mod.rs`; this crate makes one test for each
//! case and runs it on every device of the service's `[targets]`. The old entry, `dkrt_test_support::provider_contract`, stays for the services that have not moved.
//!
//! - `service_fixture`: what a service writes (four modules and what it holds).
//! - `service_hooks`: what a fixture says of the hooks (fire an entry, or judged elsewhere); the suite counts the calls.
//! - `service_manifest`: what is read from `dks/module.toml`.
//! - `part_probe`: the parts of the row of the `service!` call and the owner object that implements them.
//! - `service_declared`: what a fixture says of its parameters.
//! - `service_run`: one service on one device, which the cases read.
//! - `service_cases`: the cases and the one list of their names.
//! - `service_contract`: the macro.
extern crate std;
/// The core imports (`dkc_*`) of a service file as host functions: a service that tests with this suite links them from here and names no path of its own.
#[path = "../../test-support/stubs/core_imports.rs"]
pub mod core_imports;
pub mod part_probe;
mod service_cases;
mod service_contract;
mod service_declared;
mod service_fixture;
mod service_hooks;
mod service_manifest;
mod service_run;

// everything a fixture names, so that it imports from this crate only
#[doc(hidden)]
pub use dkrt_abi::keys::KeysCopy;
pub use dkrt_test_support::__dk_contract_cases;
pub use dkrt_test_support::contract::{Dsp, Init, Late, Module, ParkedKnobs, Rows, Work};
pub use dkrt_test_support::{subject, FakeCore, Recipe, RowBuilder};
pub use part_probe::{Probe, RowParts};
pub use service_cases::{a_knob_is_set_by_name, case, cases, Case};
pub use service_contract::{manifest_of, run_case, Applied};
pub use service_declared::Declared;
pub use service_fixture::{
    AbsentRows, Changed, HeldPool, Modules, OwnerGuard, ServiceFixture, Wiring,
};
pub use service_hooks::Hooks;
pub use service_manifest::{device_name, Limit, Pool, Record, ServiceManifest};
pub use service_run::{row_kinds, ServiceRun};
