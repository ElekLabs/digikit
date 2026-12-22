//! `sequencer` service: the step sequencer's trig pipeline, reached through the core site relay (docs/plans/sequencer.md, docs/plans/site-relay.md, finding 194).
//!
//! A neutral crate, loaded as the service file `dks/` makes of it. The one firmware site is the call of the audio-track trig builder, which runs in the per-tick interrupt: the relay
//! stub saves the registers and calls the hook of the file with a [`dkrt_abi::site_frame::SiteFrame`]. Owners, each with private state:
//! - [`trig_build::TrigBuild`]: one builder call (its track) decoded from the frame.
//! - [`led_write::LedWrite`] and [`trig_led::TrigLed`]: the second site, the grid's step loop write of a trig key's LED (UI task); a trig the mask rests shows the device's look. [`transport::Transport`] tells it whether the transport is stopped, when the keys show the mask of pass 0.
//! - [`trig_pipeline::TrigPipeline`]: runs a trig through the stages in order (Silence and the Change gate built; Repeat and Create empty) and answers with a [`verdict::Verdict`].
//! - [`change::Change`]: stage 2, `admit`: the trig's step against the mask a module published ([`step_masks::StepMasks`], a `Shared` static the interrupt reads in one masked section). A mask published for pass 0 is the first pass of every start, kept until replaced or released. A module that never publishes pass 0 has its first pass after each start play as programmed, where the mask of the last run stayed in force before; the modules that publish masks (mantra and the test fixture `sequencer-mask`) both publish pass 0.
//! - [`track_owners::TrackOwners`]: which module owns which track for trig shaping (one owner a track; a second claim is `E_CLAIMED`).
//! - [`pass_clock::PassClock`]: tells the owner of a track that it began a pass, in the UI pass before the service's owner is entered, through [`pass_counters::PassCounters`] (the firmware's counter, a seam).
//! - [`pass_number::PassNumber`]: a pass is 28 bits (the event, the masks and the counter meet there), one owner of the packing and the order across the wrap.
//! - [`shape_log::ShapeLog`]: the log records of trig shaping (a refused claim, a late mask), the registry's kinds.
//! - [`silence::Silence`]: stage 1, the combined skip mask in a [`dkrt_abi::shared::Shared`] static the interrupt reads in a masked section, never through the owner.
//! - [`skip_claims::SkipClaims`]: which module wants which tracks skipped; the mask is their union.
//! - [`track_length::TrackLength`]: how many steps a track plays before it wraps, by the firmware's rule, over [`pattern_fields::PatternFields`] (the firmware's pattern fields, a seam).
//! - [`pattern_record::pattern_in_use`] and [`pattern_record::Layout`]: which of the firmware's two pattern records a track plays, and how its four fields are read (a byte at a time; plain code over numbers and bytes).
//! - [`tracks_facet::TracksFacet`]: the device's track count, one impl a device from its profile; the owner is generic over it. [`trig_look::TrigLook`]: the device's LED values of the trig keys, one impl a device.
//! - [`playhead::Playhead`]: the step a track plays now, as the mask indexes it, over [`current_steps::CurrentSteps`] (the firmware's counter), [`track_length::TrackLength`] and [`transport::Transport`]; [`view_page::ViewPage`]: the page of 16 steps the trig keys show (the project settings' one value, a seam).
//! - [`sequencer::Sequencer`]: the owner of the service (it holds the claims and is the only writer of the mask).
#![deny(clippy::fn_to_numeric_cast_any)]
#![no_std]
#[cfg(test)]
extern crate std;
/// The tables the stages read are statics, one set for the process: every test that touches one takes this lock.
#[cfg(test)]
pub(crate) static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
pub mod change;
pub mod current_steps;
pub mod led_write;
pub mod mask_bits;
pub mod pass_clock;
pub mod pass_counters;
pub mod pass_number;
pub mod pattern_fields;
pub mod pattern_record;
pub mod pattern_trigs;
pub mod playhead;
pub mod sequencer;
pub mod shape_log;
pub mod silence;
pub mod skip_claims;
pub mod step_flags;
pub mod step_masks;
pub mod step_set;
pub mod taken;
pub mod track_length;
pub mod track_owners;
pub mod tracks_facet;
pub mod transport;
pub mod trig_build;
pub mod trig_edit;
pub mod trig_led;
pub mod trig_look;
pub mod trig_pipeline;
pub mod verdict;
pub mod view_page;

pub use change::Change;
pub use current_steps::CurrentSteps;
pub use led_write::LedWrite;
pub use pass_clock::PassClock;
pub use pass_counters::PassCounters;
pub use pass_number::PassNumber;
pub use pattern_fields::{PatternFields, StepTrigs, TrackFields};
pub use pattern_record::{pattern_in_use, Bytes, Layout};
pub use pattern_trigs::{PatternTrigs, TrackTrigs};
pub use playhead::Playhead;
pub use sequencer::Sequencer;
pub use shape_log::ShapeLog;
pub use silence::Silence;
pub use skip_claims::SkipClaims;
pub use step_masks::StepMasks;
pub use step_set::StepSet;
pub use taken::Taken;
pub use track_length::TrackLength;
pub use track_owners::TrackOwners;
pub use tracks_facet::{Dn2Tracks, Dt2Tracks, StTracks, TracksFacet};
pub use transport::Transport;
pub use trig_build::TrigBuild;
pub use trig_edit::{Op, Refusal, TrigEdit};
pub use trig_led::TrigLed;
pub use trig_look::{Dn2TrigLook, Dt2TrigLook, StTrigLook, TrigLook};
pub use trig_pipeline::TrigPipeline;
pub use verdict::Verdict;
pub use view_page::ViewPage;
