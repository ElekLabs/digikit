//! patchkit-wasm: The C ABI of patchkit for the browser (`wasm32`).
//! One of the concept crates `patchkit` is split into (docs/plans/patchkit-split.md).

#[macro_use]
extern crate patchkit_firmware;

pub mod wasm;
pub(crate) use patchkit_apply::apply;
pub(crate) use patchkit_apply::fit;
pub(crate) use patchkit_apply::flash;
pub(crate) use patchkit_apply::verify;
pub(crate) use patchkit_build::build;
pub(crate) use patchkit_firmware::error;
pub(crate) use patchkit_firmware::firmware;
pub(crate) use patchkit_firmware::flash_rpc;
pub(crate) use patchkit_firmware::port;
pub(crate) use patchkit_gen::modgen;
pub(crate) use patchkit_module::dkm;
pub(crate) use patchkit_module::dkmod;
pub(crate) use patchkit_module::header_decode;
pub(crate) use patchkit_module::module;
pub(crate) use patchkit_module::module_declaration;
pub(crate) use patchkit_module::pack;
pub(crate) use patchkit_module::syspkg;
pub(crate) use patchkit_module::typed;
