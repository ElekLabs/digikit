//! `__NAME__` service (docs/design/service-standard.md): the neutral crate, loaded as the service file `dks/` makes of it. It reaches the runtime only through `dkrt-abi` (`CoreApi`)
//! and the SDK crate: every function that needs the core takes it by reference (`core: &C`, `C: CoreApi`), so a host test passes a `FakeCore`.
//!
//! One file for each concept: [`__NAME__`] (the owner object and its parts), [`validate`] (the rule for the records of one module, the free function that `patchkit records --check`
//! and the record rules call). The crate exports only `dk_module` (the entry that carries its `ProviderRow`) and `DKRT_*` state; it has no assembler and names no firmware (that is `dks/`).
#![no_std]
#[cfg(test)]
extern crate std;
mod __NAME__;
mod validate;

pub use __NAME__::__CAMEL__;
pub use validate::validate;
