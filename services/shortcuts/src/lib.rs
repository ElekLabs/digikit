//! `shortcuts` service: the keys that fire the actions of the loaded modules (docs/plans/shortcuts.md). The modules declare both as const tables (`dk_module_actions`, `dk_module_bindings`);
//! the runtime core reads them, and the service asks the core (`CoreApi::bindings`, `actions`, `action`, `fire`).
//!
//! A neutral crate, loaded as the service file `dks/` makes of it. It reaches the runtime only through `dkrt-abi` (`CoreApi`, interface C) and the SDK crate: every
//! function that needs the core takes it by reference (`core: &C`, `C: CoreApi`), so a host test passes a `FakeCore` and the runtime passes its `RealCore`.
//! The crate exports only `dk_module` (the entry that carries its `ProviderRow`); it has no assembler and names no firmware (that is `dks/`).
//!
//! Owner objects, each with private state:
//! - [`key_range::KeyRange`] and [`key_pair::KeyPair`]: the press keys of a binding (one key or a group) and the hold key with them: the one range rule.
//! - [`chords::KeyState`]: which logical keys are held; [`chords::ChordMatcher`]: the binding a press completes and the calls it decides on; [`chords::Capture`]: the next chord, taken instead of fired; [`chords::classify_flags`]: the flags of a firmware key event.
//! - [`bindings::KeyBindings`]: the one table derived from the core's binding list, rebuilt when its revision moved; the first owner of clashing keys keeps the binding.
//! - `listing` and `capture_now`: the list of actions and the capture as they are now, read by the `Query` part and by the module calls.
//! - [`module_calls`]: the calls a module makes (`dk_shortcuts_*`), in typed structs.
//! - [`core_lists`] and [`paged::Paged`]: the core's lists of actions and key bindings, a few rows at a time.
//! - [`subscription`]: the service's one row of the platform's shared table `key_subscribers` (`core/input`), taken with `table_hold_free` when the service starts. The file gives
//!   the routine's address through [`subscription::KeyRoutine`]; the table clears the row when the service stops.
//! - [`shortcuts::Shortcuts`]: the owner of the service, one instance in the file's cell, over a `KeyRoutine`. It holds the parts above, takes the key events (`on_key`: [`shortcuts::Verdict`]),
//!   and implements `Provider` (lifecycle), `Ticker` (the UI pass) and `Query` ([`query`]: `Q_LIST` lists the actions, `Q_REVISION` says when to list again, `Q_CAPTURE` reports the capture) and `Command` ([`command`]: the capture of the next chord).
//!
#![no_std]
#[cfg(test)]
extern crate std;
pub mod bindings;
mod capture_now;
pub mod chords;
pub mod command;
pub mod core_lists;
pub use dkrt_sdk::{key_pair, key_range};
mod listing;
pub mod module_calls;
pub mod page;
pub mod paged;
pub mod query;
pub mod shortcuts;
pub mod subscription;
