//! `machines` service: run-time machine types, parameters, page clicks, native pages and the voice rows of the DSP section (docs/plans/runtime-and-services.md, R10).
//!
//! The rules of the service file `machines.dks` (`dks/`), in a crate of their own. It reaches the runtime only through `dkrt-abi`: `CoreApi` (interface C: the registry and DSP
//! loader state, the type map, the parameter rows, the native page calls) and `Fw` (the firmware's parameter page, for a click's flow). Every function that needs one takes
//! it by reference (`core: &C`, `fw: &impl Fw`): the service file passes its `ImportCore` and `DkFw`, a host test a `FakeCore` and a `FakeFw`. The click state, the
//! collection of the module that loads, the parking passes and the state between `attach` and `apply` belong to the owner `Machines`; the numbers are `TypeNumbers`; the
//! voice rows are `Voices` and the guard is a table the service keeps by name (README.md).
//! Layout (README.md): `machines` (the owner `Machines` with `Provider`, `Ticker` and `Describe`; its folder holds the `Records` and `DspPart` impl blocks and the `State`), `registry`
//! (row counts and owners that most parts read), `published` (what the MODULES reply reads), `module_report` (the MODULES reply), and one folder or file for each concept:
//! `type_numbers` (sticky numbers, their carry over a reload, the rows of the firmware tables), `machine_list` (the list, the image table, the selection view), `module_records`
//! (records in: `check`, `record_rules`, `apply`; out: `unload`, `parking`), `voices` (voice rows, declared ranges, faults, `dsp/`, the peer voice host), `controls` (click
//! queue, held keys, key capture, knob turns, parameter access, row gate), `device` (profile, service device, machine tracks), `native_page/` (the native pages, the source
//! view's pages and knobs, `track_machine`) and `declared/` (the collection of a module's entries, its lowering and its commit). Tests that cross the crate are in `tests/`.
#![no_std]
#[cfg(any(test, feature = "test-support"))]
extern crate std;

pub mod choices;
pub mod controls;
pub mod declared;
pub mod device;
pub mod gen_resources;
pub mod machine_list;
pub mod machines;
pub mod module_records;
pub mod module_report;
pub mod native_page;
pub mod native_words;
mod parameter_store;
pub mod published;
pub mod registry;
pub mod type_numbers;
pub mod voices;

pub use module_records::records::validate;

pub(crate) use device::device_profile::profile;
