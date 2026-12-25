//! `__NAME__` service (docs/design/service-standard.md): the neutral crate, loaded as the service file `dks/` makes of it. It reaches the runtime only through `dkrt-abi` (`CoreApi`)
//! and the SDK crate, so a host test runs it over a `FakeCore`.
//!
//! One file for each concept: [`__NAME__`] (the owner object and its parts) and [`records`] (the rule for the records of one module: its free [`validate`] is what
//! `patchkit records --check` and the record rules call). The crate exports only `dk_module` (the entry that carries its `ProviderRow`) and `DKRT_*` state; it has no
//! assembler and names no firmware (that is `dks/`).
#![no_std]
#[cfg(test)]
extern crate std;
mod __NAME__;
pub mod records;

pub use __NAME__::__CAMEL__;
pub use records::validate;
