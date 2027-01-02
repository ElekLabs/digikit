//! Sound memory: a range of the DSP's DDR that the ColdFire gives out in regions and fills over link port 0 (docs/design/dn2-sample-pool.md).
//! Its caller reserves bytes, names a source of their pages, asks for the state and releases the region ([`Memory`]). It knows nothing of
//! what the bytes are. This crate owns the pages, the queue of fills, the worker task, the link, its resends and the abort of a fill.
//!
//! `sound_memory` the owner, `pages` its free ranges, `fill` one fill on the worker task, `link` the road to the DSP. The DSP end is the
//! page receiver of the service file (`dks/dsp/page-receiver-dn2.s`).
#![no_std]
#[cfg(any(test, feature = "fake"))]
extern crate std;

#[cfg(any(test, feature = "fake"))]
mod fake;
mod fill;
mod link;
mod memory;
mod pages;
mod region;
mod sound_memory;
mod source;

#[cfg(any(test, feature = "fake"))]
pub use fake::FakeMemory;
pub use fill::FillJob;
pub use link::{send_frame, Link, Lp0Port};
pub use memory::{Fault, Memory, Refused, State};
pub use region::Region;
pub use sound_memory::{SoundMemory, REGIONS};
pub use source::{ReadFailed, Scratch, Source, PAGE_BYTES, SCRATCH_BYTES};
