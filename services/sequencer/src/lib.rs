//! `sequencer` service: the step sequencer's trig builder, reached through the core site relay (docs/plans/site-relay.md, finding 189).
//!
//! A neutral crate, loaded as the service file `dks/` makes of it. The one firmware site is the entry of the audio-track trig builder, which runs in the per-tick interrupt: the relay
//! stub saves the registers and calls the hook of the file with a [`dkrt_abi::site_frame::SiteFrame`]. Owners, each with private state:
//! - [`trig_build::TrigBuild`]: one builder call (its track) decoded from the frame.
//! - [`track_mute::TrackMute`]: a mute mask, nothing more.
//! - [`mute_claims::MuteClaims`]: which module holds which mutes; the mask is their merge.
//! - [`sequencer::Sequencer`]: the owner of the service (it holds the claims). The mask lives in a [`dkrt_abi::shared::Shared`] static that the interrupt reads in a masked section, never through the owner.
//!
//! Prototype scaffolding: mute and solo are module policy. The service will offer the mechanism (a trig callback chain, with resources and records for the slots and an ISR budget).
//! `TrackMute`, `MuteClaims`, `Sequencer::decide` and the import `dk_sequencer_track_mute` are the relay proof's scaffolding and will be replaced; their `since` is provisional until release.
#![no_std]
#[cfg(test)]
extern crate std;
pub mod mute_claims;
pub mod sequencer;
pub mod track_mute;
pub mod trig_build;

pub use sequencer::Sequencer;
pub use track_mute::TrackMute;
pub use trig_build::TrigBuild;
