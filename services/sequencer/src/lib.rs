//! `sequencer` service: the step sequencer's trig pipeline, reached through the core site relay (docs/plans/sequencer.md, docs/plans/site-relay.md, finding 194).
//!
//! A neutral crate, loaded as the service file `dks/` makes of it. The one firmware site is the call of the audio-track trig builder, which runs in the per-tick interrupt: the relay
//! stub saves the registers and calls the hook of the file with a [`dkrt_abi::site_frame::SiteFrame`]. Owners, each with private state:
//! - [`TrigBuild`]: one builder call (its track) decoded from the frame.
//! - [`LedWrite`] and [`TrigLed`]: the second site, the grid's step loop write of a trig key's LED (UI task); a trig the mask rests shows the device's look. [`Transport`] tells it whether the transport is stopped, when the keys show the mask of pass 0.
//! - [`TrigPipeline`]: runs a trig through the stages in order (Silence and the Change gate built; Repeat and Create empty) and answers with a [`Verdict`].
//! - [`Change`]: stage 2, `admit`: the trig's step against the mask a module published ([`StepMasks`], a `Shared` static the interrupt reads in one masked section). A mask published for pass 0 is the first pass of every start, kept until replaced or released. A module that never publishes pass 0 has its first pass after each start play as programmed, where the mask of the last run stayed in force before; the modules that publish masks (mantra and the test fixture `sequencer-mask`) both publish pass 0.
//! - [`TrackOwners`]: which module owns which track for trig shaping (one owner a track; a second claim is `E_CLAIMED`).
//! - [`PassClock`]: tells the owner of a track that it began a pass, in the UI pass before the service's owner is entered, through [`PassCounters`] (the firmware's counter, a seam).
//! - [`PassNumber`]: a pass is 28 bits (the event, the masks and the counter meet there), one owner of the packing and the order across the wrap.
//! - [`ShapeLog`]: the log records of trig shaping (a refused claim, a late mask), the registry's kinds.
//! - [`Silence`]: stage 1, the combined skip mask in a [`dkrt_abi::shared::Shared`] static the interrupt reads in a masked section, never through the owner.
//! - [`SkipClaims`]: which module wants which tracks skipped; the mask is their union.
//! - [`TrackLength`]: how many steps a track plays before it wraps, by the firmware's rule, over [`PatternFields`] (the firmware's pattern fields, a seam).
//! - [`pattern_in_use`] and [`Layout`]: which of the firmware's two pattern records a track plays, and how its four fields are read (a byte at a time; plain code over numbers and bytes).
//! - [`tracks_facet::TracksFacet`]: the device's track count, one impl a device from its profile; the owner is generic over it. [`TrigLook`]: the device's LED values of the trig keys, one impl a device.
//! - [`Playhead`]: the step a track plays now, as the mask indexes it, over [`CurrentSteps`] (the firmware's counter), [`TrackLength`] and [`Transport`]; [`ViewPage`]: the page of 16 steps the trig keys show (the project settings' one value, a seam).
//! - [`sequencer::Sequencer`]: the owner of the service (it holds the claims and is the only writer of the mask).
#![no_std]
#[cfg(test)]
extern crate std;
/// The tables the stages read are statics, one set for the process: every test that touches one takes this lock.
#[cfg(test)]
pub(crate) static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
mod firmware;
mod leds;
mod pattern;
mod sequencer;
mod shaping;
mod skipping;
mod tracks_facet;
mod trig;

pub use firmware::{
    current_steps::CurrentSteps, pass_counters::PassCounters, transport::Transport,
    view_page::ViewPage,
};
pub use leds::{
    led_write::LedWrite,
    trig_led::TrigLed,
    trig_look::{Dn2TrigLook, Dt2TrigLook, StTrigLook, TrigLook},
};
pub use pattern::fields::{PatternFields, StepTrigs, TrackFields};
pub use pattern::record::{pattern_in_use, Bytes, Layout};
pub use pattern::step_set::StepSet;
pub use pattern::trig_edit::{Op, Refusal, TrigEdit};
pub use pattern::trigs::{same_record, PatternTrigs, TrackTrigs};
pub use sequencer::Sequencer;
pub use shaping::step_masks::{StepMasks, MASK_BYTES};
pub use skipping::silence::{Silence, MASK_BITS};
pub use skipping::skip_claims::HOLDERS;
pub use tracks_facet::{Dn2Tracks, Dt2Tracks, StTracks, TracksFacet};
pub use trig::{trig_build::TrigBuild, trig_pipeline::TrigPipeline, verdict::Verdict};
