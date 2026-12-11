//! `shortcuts` service: key combinations that modules bind with `dk_shortcuts_bind` (docs/plans/shortcuts.md).
//!
//! A neutral crate, loaded as the service file `dks/` makes of it. It reaches the runtime only through `dkrt-abi` (`CoreApi`, interface C) and the SDK crate: every
//! function that needs the core takes it by reference (`core: &C`, `C: CoreApi`), so a host test passes a `FakeCore` and the runtime passes its `RealCore`.
//! The crate exports only `dk_module` (the entry that carries its `ProviderRow`); it has no assembler and names no firmware (that is `dks/`).
//!
//! Owner objects, each with private state:
//! - [`key_range::KeyRange`] and [`key_pair::KeyPair`]: the press keys of a binding (one key or a group) and the hold key with them: the one range rule.
//! - [`keys::KeyState`]: which logical keys are held.
//! - [`bindings::BindingTable`]: the bindings of all modules, by owner; the first owner of clashing keys keeps the binding.
//! - [`binding_layers::BindingLayers`]: which keys each action has (today the module's default alone).
//! - [`callback_offset::CallbackOffset`]: where a callback sits in a module image as a SHORTCUT record holds it (the offset plus one lives there alone); a binding's callbacks are `ModuleCallback`s of `dkrt-abi`, the only way the service runs module code.
//! - [`builder::Builder`]: the collection of the builder calls `dk_shortcuts_open` and `dk_shortcuts_bind` while a module's `init` runs.
//! - [`subscription`]: the service's one row of the platform's shared table `key_subscribers` (`core/input`), taken with `table_hold_free` when the service starts. The file gives
//!   the routine's address through [`subscription::KeyRoutine`]; the table clears the row when the service stops.
//! - [`shortcuts::Shortcuts`]: the owner of the service, one instance in the file's cell, over a `KeyRoutine`. It holds the three first above, takes the key events (`on_key`: [`shortcuts::Verdict`]),
//!   and implements `Provider` (lifecycle), `Ticker` (the UI pass) and `Query` ([`query`]: `Q_LIST` lists the bindings).
//!
//! Modules: [`builder`] (the builder call and the commit that writes the records), [`records`] (the `Records` part, and [`records::validate`], the entry that
//! `patchkit records --check` calls), [`rule`] (the rule for the records of one module, `check_set`, and the record layout).
#![no_std]
#[cfg(test)]
extern crate std;
pub mod binding_layers;
pub mod bindings;
pub mod builder;
pub mod callback_offset;
pub use dkrt_sdk::{key_pair, key_range};
pub mod keys;
pub mod query;
pub mod records;
pub mod rule;
pub mod shortcuts;
pub mod subscription;
