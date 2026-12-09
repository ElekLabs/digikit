//! `sequencer` service: the step sequencer's trig pipeline, reached through the core site relay (docs/plans/sequencer.md, docs/plans/site-relay.md, finding 193).
//!
//! A neutral crate, loaded as the service file `dks/` makes of it. The one firmware site is the call of the audio-track trig builder, which runs in the per-tick interrupt: the relay
//! stub saves the registers and calls the hook of the file with a [`dkrt_abi::site_frame::SiteFrame`]. Owners, each with private state:
//! - [`trig_build::TrigBuild`]: one builder call (its track) decoded from the frame.
//! - [`trig_pipeline::TrigPipeline`]: runs a trig through the stages in order (Silence built; Change, Repeat and Create empty) and answers with a [`verdict::Verdict`].
//! - [`silence::Silence`]: stage 1, the combined skip mask in a [`dkrt_abi::shared::Shared`] static the interrupt reads in a masked section, never through the owner.
//! - [`skip_claims::SkipClaims`]: which module wants which tracks skipped; the mask is their union.
//! - [`sequencer::Sequencer`]: the owner of the service (it holds the claims and is the only writer of the mask).
#![no_std]
#[cfg(test)]
extern crate std;
pub mod sequencer;
pub mod silence;
pub mod skip_claims;
pub mod trig_build;
pub mod trig_pipeline;
pub mod verdict;

pub use sequencer::Sequencer;
pub use silence::Silence;
pub use skip_claims::SkipClaims;
pub use trig_build::TrigBuild;
pub use trig_pipeline::TrigPipeline;
pub use verdict::Verdict;
