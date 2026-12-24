//! `machines` service: run-time machine types, parameters, page clicks, native pages and the voice rows of the DSP section (docs/plans/runtime-and-services.md, R10).
//!
//! A crate of its own, linked into the runtime object. It reaches the runtime only through `dkrt-abi`: `CoreApi` (interface C: the registry and DSP loader
//! state, the type map, the parameter rows, the native page calls), and `Fw` (the firmware's parameter page, for a click's flow). Every function that needs
//! one takes it by reference (`core: &C`, `fw: &impl Fw`): the runtime passes its `RealCore` and `RuntimeFw` (zero-sized types, so the calls are static) and a
//! host test passes a `FakeCore` and a `FakeFw`. The click state, the collection of the builder calls, the parking passes and the state between `attach` and `apply` belong to the owner `Machines`; the
//! registry, the numbers, the voice rows and the guard are tables the service keeps by name (README.md). The runtime's hooks (`dkrt_page_key`, `dkrt_page_turn`) are thin wrappers in `handlers.rs`.
//! Layout (README.md): `machines` (the owner `Machines` with `Provider`, `Ticker` and `Describe`, and the state the old statics held; its folder holds the `Records` and `DspPart` impl blocks and the `State`), `records` (the free
//! `validate` and the record exports), `published` (what the MODULES reply reads), `dsp/` (the voice rows' loader steps), `apply` (`attach` and the per-record `apply`: the rows of a module), `check/` (the load check),
//! `carry` (the bytes a reload hands to the next copy), `unload` and `parking` (give rows back; absent numbers), `registry` (the registry state), `slots/` (the click state; host tests in `slots/tests.rs`), `build/` (the builder
//! calls and their commit), `assign` (sticky type numbers), `guard` (the machine guard's diagnostics), `modules` (the MODULES reply), `validate` (the record rules), `rows` (the
//! voice rows), `info` (the image table), `device_profile` (the device's profile), `service_device` (the click id of encoder A and the track count for each device, generated), `machine_tracks` (the tracks that can hold one of our machines), `row_gate` and `track_machine` (what a turn and a page may do on a track past that count), `held_keys` (the mode and step keys held during a turn), `list` (the machine list and rank tables), `selection_view` (the machine selection view), `native_page/` (the native page record, its checks, the page logic and the page table the owner holds), `paramapi`, `source_knob` (the parameter code of a source view's knob). Tests that cross the
//! crate are in `tests/`.
#![no_std]
#[cfg(test)]
extern crate std;

pub mod build;
pub mod controls;
pub mod device;
pub mod machine_list;
pub mod machines;
pub mod module_records;
pub mod module_report;
pub mod native_page;
mod published;
pub mod registry;
pub mod type_numbers;
pub mod voices;

pub use module_records::records::validate;

pub(crate) use device::device_profile::profile;
