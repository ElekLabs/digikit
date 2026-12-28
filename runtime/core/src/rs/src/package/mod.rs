//! The system package: what the resident core loads and runs over the package graph. The loader and the lifecycle (the package manager), the DSP transport and
//! the services' tables, the handlers of the module commands and the module admin commands, the module file and settings files, the live reload and the
//! capacity.
//!
//! The resident core reaches this folder only through the hooks (`hooks.rs`, `dkrt_abi::hooks`; one call, `hooks::install`, in `init_once`); this folder calls the
//! resident core through `crate::` paths until the resident table (S7) replaces them.

pub(crate) mod admission;
pub(crate) mod bindings;
pub(crate) mod boot_idx;
pub(crate) mod boot_steps;
pub(crate) mod capacity;
pub mod collect;
pub(crate) mod commands;
pub mod core_api;
pub(crate) mod declarations;
pub mod dsp;
pub mod dsp_stats;
pub mod entry;
pub(crate) mod files;
mod focus;
pub mod playhead;
pub(crate) mod unplaced;
pub(crate) mod viewport;
#[rustfmt::skip]
pub(crate) mod gen_services;
pub(crate) mod handlers;
// The artifact's entry symbol and panic handler: only in the `package-image` build (`[system_package]` of module.toml).
pub(crate) mod hooks;
#[cfg(feature = "package-image")]
mod image;
pub(crate) use hooks::attach;
pub(crate) mod host_dir;
pub(crate) mod imports;
pub(crate) mod invariants;
pub(crate) mod lifecycle;
pub(crate) mod link;
pub(crate) mod loader;
pub(crate) mod menu;
// The C menu's symbols: only the package artifact links the menu.
#[cfg(test)]
pub(crate) mod cleanup_tests;
#[cfg(test)]
pub(crate) mod fake_checked_images;
#[cfg(test)]
pub(crate) mod fixture_provider;
pub(crate) mod live_cmds;
#[cfg(feature = "package-image")]
mod menu_link;
pub(crate) mod menu_rows;
pub(crate) mod module_cmds;
mod module_scope;
mod module_ui;
mod modules_request;
pub(crate) mod parameters;
pub(crate) mod provider_rows;
pub(crate) mod records;
pub mod refusal_detail;
pub mod registry;
pub mod reload;
pub(crate) mod removed_modules;
pub(crate) mod resident;
pub mod scan;
pub(crate) mod settings;
#[cfg(test)]
mod settings_callers_tests;
#[cfg(test)]
mod settings_cores_tests;
pub(crate) mod settings_overlay;
pub(crate) mod settings_reload;
pub(crate) mod svc_imports;
pub(crate) mod tables;
pub(crate) mod ui_components;
