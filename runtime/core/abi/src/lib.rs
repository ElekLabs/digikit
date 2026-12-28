//! dkrt-abi: the interfaces of the digikit runtime (docs/ARCHITECTURE.md, "Three interfaces") and the pure types and constants they share.
//!
//! - `core_api`: interface C, `CoreApi`: what a service calls in the core (parameter rows, the module table, settings, the log, jobs, the DSP link).
//! - `core_imports`: interface C as the `dkc_*` imports of a service file (one macro list; `dkrt-svc-rt` and the runtime expand it); `gen_core_tables`: the platform-table verbs at its end, generated from `sdk/sdk.toml`.
//! - `service`: interface B, `ServiceTable` (the walks over the loaded `ProviderHandle`s) and the context types of the calls; `provider`: the `ProviderRow` of part tables over an owner object.
//! - `platform`: `Platform`, the interface to the device and the firmware under the core, with `DeviceProfile` (`profiles`: one generated constant per device file).
//! - `plan`: `Verdict` and `Reason`, the boot planner's answer for a module (R7).
//! - `state`: the state of each module of the boot selection (R11: `BootStates`, `classify`) and the `LOADS` v2 reply bytes.
//! - `fw`: `Fw`, the firmware's parameter page as a service sees it (the runtime implements it; tests fake it).
//! - `keys`: the copy of a module's header table that the commit reads (`KeysCopy`).
//! - `hooks`: `PackageHooks`, what the resident core calls on the system package (one typed entry per crossing, grouped by owner; a missing entry has a default in the core).
//! - `dev_addr`: `DevAddr`, a device address as its own type (the host maps it through an installed `AddressSpace`).
//! - `module`: `Module`, `Ctx` and the names of the log (`LOG_NAME`, `PROVIDER_IDX`); `boot_path`: the selection index a file takes; `fw_id`: the image's firmware identity; `store_path`: string rules of store paths.
//! - `keep_layout`: who has which bytes of the RAM a soft reset keeps.
//! - `removed_modules`: the modules the user removed while a project was open, kept over a soft reset.
//! - `written_stores`: which stores a saved change of the user's bindings wrote.
//! - `stock_combo`: what the stock firmware does on a combination of keys (`stock_tables`: generated from `devices/*-keys.toml`), for the SHORTCUTS page.
//! - `dsp`, `registry`, `mem`: types, constants and helpers with no state. The core owns the objects (`DKRT_DSP`, `DKRT_REG`) and hands them out through `CoreApi`.
//!
//! This crate never depends on the runtime crate: a function that needs the core's state belongs to `CoreApi`, so the dependency arrows between the core and the
//! services point at this crate and nowhere else. `#![no_std]`; no allocation, no vtables.
#![no_std]
#![deny(improper_ctypes, improper_ctypes_definitions)]

#[cfg(test)]
extern crate std;

pub mod binding;
pub mod boot_path;
pub mod boot_paths;
pub mod command;
pub mod core_api;
pub mod core_imports;
pub mod declared;
pub mod dev_addr;
pub mod dsp;
pub mod dsp_kind;
pub mod fw;
pub mod fw_id;
pub mod gen_core_tables;
pub mod gen_svc_abi;
pub mod handoff;
pub mod hooks;
pub mod host_dir;
pub mod image;
pub mod keep_layout;
pub mod keys;
pub mod link;
pub mod log;
pub mod mem;
pub mod module;
pub mod module_callback;
pub mod package;
pub mod package_platform;
pub mod parameter;
pub mod plan;
pub mod platform;
pub mod playhead;
pub mod profiles;
pub mod provider;
pub mod record_mask;
pub mod regcheck;
pub mod registry;
pub mod removed_modules;
pub mod resident;
pub mod runtime_state;
pub mod save_refusal;
pub mod service;
mod service_table;
pub mod settings_owner;
pub mod settings_refusal;
pub mod settings_reply;
pub mod settings_scope;
#[cfg(test)]
mod settle_tests;
pub mod table_info;
pub mod table_place;
pub use service_table::{DESCRIBE_WORDS, SCRATCH_ALIGN};
pub mod sha256;
pub mod shared;
pub mod site_frame;
pub mod state;
pub mod stock_combo;
mod stock_tables;
pub mod storage;
pub mod store_path;
pub mod store_reader;
pub mod ui_task;
pub mod version;
pub mod written_stores;

/// The module record index ceiling (`[limits.max] modules` of sdk/sdk.toml; the device files' `[limits] modules` may not exceed it): the loader's records below it are modules.
pub use dkrt_sdk::REC_CEIL;
/// The first provider record: the loader keeps the provider files' records after the module records, provider `j` at `PROVIDER_BASE + j`.
pub const PROVIDER_BASE: usize = REC_CEIL;
/// Module records and the records of the provider files (`dkrt_sdk::PROVIDER_MAX`): what the loader keeps per loaded file.
pub const REC_MAX: usize = PROVIDER_BASE + dkrt_sdk::PROVIDER_MAX;
