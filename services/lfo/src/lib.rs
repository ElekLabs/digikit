//! `lfo` service: the shapes an LFO is read through, in an owner-tracked table (docs/plans/runtime-and-services.md, R7 and R12-1).
//!
//! A crate of its own, linked into the runtime object. It reaches the runtime only through `dkrt-abi` (`CoreApi`, interface C) and the SDK crate: the
//! service never names the runtime. The runtime names `Lfo` once, in the generated service table (`gen_services.rs`). Layout: [`lfo`] (the owner `Lfo`: `Provider`, `Records`),
//! [`query`] (`Query`), [`shape`] (the shape types and limits that every part imports), [`wave_numbers`] (the number of each shape key), [`waves`] (the service's rows of the platform
//! table `lfo_waves`), [`shape_table`] (the shapes that are kept), [`shape_pictures`] (the pictures of them), [`picture`] (drawing a picture), [`wave_range`] (the WAVE maximum in the
//! parameter table), [`shape_rule`] (the rule every shape module meets, shared with `patchkit records --check`), `tests/` (host tests over `FakeCore`).
#![no_std]
#[cfg(test)]
extern crate std;
pub mod gen_resources;
pub mod lfo;
pub mod picture;
pub mod query;
pub mod shape;
pub mod shape_pictures;
pub mod shape_rule;
pub mod shape_table;
pub mod wave_numbers;
pub mod wave_range;
pub mod waves;
pub use shape_rule::validate;
