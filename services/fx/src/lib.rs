//! `fx` service: effect pages, FX parameters, routes and send amounts (docs/plans/runtime-and-services.md, R9).
//!
//! A crate of its own, linked into the service file `fx.dks`. It reaches the runtime only through `dkrt-abi` (`CoreApi`, interface C) and the SDK crate.
//! Every function that needs the core takes it by reference (`core: &C`, `C: CoreApi`): the file passes its `ImportCore` (a zero-sized type over the `dkc_*` imports) and a host test
//! passes a `FakeCore`.
//! Layout (README.md): `fx` (the owner `Fx` and `fx/provider.rs`, the parts of the contract), `declared/` (a module's effects as the service takes them: the collection, its lowering and commit, the rule for the effect records),
//! `effects` (`Effects`: who holds each effect row), `dsp_rows` (`DspRows`: the words published to the DSP, and the loader's checks) and `dsp_guard`, `knobs`, `pages` and `sends` (the knobs, the page rows and list, the send cells), `route_choice`, `route`, `route_change` (the pick, its save and the reload it waits for) and `route_view`, `route_menu`
//! (FX ROUTING: the popups), `click` (the click of an effect knob: the detector and the click state of `dk_fx_param_set`), `image/` (device facts, constants and the statics the hooks read), `records` (the free `validate`, exported here), `text_copy` (`copy_text`, `copy_cstr`), `slots` (docs only: the file fills no pointer slot, see `service-check`);
//! `tests/` (host tests over `FakeCore`).
#![no_std]
#[cfg(test)]
extern crate std;
pub mod click;
mod click_ids;
pub mod declared;
pub mod dsp_guard;
pub mod dsp_rows;
pub mod effects;
pub mod fx;
pub mod gen_resources;
pub mod image;
pub mod knobs;
pub mod page_plan;
pub mod pages;
mod parameter_store;
pub(crate) mod placement;
pub mod project_part;
pub mod records;
pub mod route;
pub mod route_change;
pub mod route_choice;
pub mod route_menu;
pub mod route_view;
pub mod sends;
pub mod slots;
pub(crate) mod text_copy;
pub mod view_pages;
pub use records::validate;
#[cfg(test)]
pub(crate) mod test_lock;
