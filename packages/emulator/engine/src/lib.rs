//! `digi-engine`: the guest of the emulator control stack.
//!
//! - [`Engine`]: the coupled runtime, the firmware session around it, the jobs and scheduled inputs that advance it, and
//!   everything a request reads from or writes to it. It knows nothing of the control protocol, the event transport or the
//!   host's files (see `engine.rs`).
//! - [`firmware`], [`runtime_patch`]: firmware section and DSP analysis, and the patched-runtime build the engine installs.
//! - [`sharc_profile`]: the DSP execution count figures the engine reports.
//!
//! The plumbing (`digi-control`) depends on this crate, never the reverse.

mod card_additions;
mod card_identity;
mod card_image;
pub mod cards;
#[cfg(feature = "sharc")]
mod dsp_init_store;
mod engine;
pub mod firmware;
mod hashed_image;
mod load_offers;
mod overlay;
mod pair_dir;
mod pair_key;
mod resume;
pub mod runtime_patch;
pub mod sharc_profile;
mod stored_files;

pub use card_identity::{card_identity, card_snapshot_key};
pub use card_image::{card_for, runtime_from};
pub use engine::*;
pub use hashed_image::HashedImage;
pub use load_offers::LoadOffers;
#[cfg(feature = "sharc")]
pub use overlay::overlay_digest;
pub use overlay::{apply_saved_overlay, merge_overlay, overlay_path, set_aside_overlay};
pub use pair_dir::{discard_pair, pair_staging_name, publish_pair};
#[cfg(feature = "sharc")]
pub use pair_key::{patched_pair_key, sharc_core_identity};
pub use resume::{
    ImportPair, MARKER, ResumeLoad, marker_bytes, pair_token, plan_resume, resume_token,
};
