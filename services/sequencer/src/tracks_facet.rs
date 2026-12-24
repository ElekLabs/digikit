//! `TracksFacet`: how many voice tracks the device has. (The LED values of the trig keys are [`crate::leds::trig_look::TrigLook`].)
//!
//! One impl a device (`Dt2Tracks`, `Dn2Tracks`, `StTracks`), each read from the device's generated profile (`[digikit] tracks` of `devices/*.toml`), so a number lives in device data and nowhere in code. The trait has no default method: an impl
//! that lacks one does not compile. The service file picks its impl at build time (`dks/src/device_tracks.rs`), so the owner is monomorphised for the one device the file is built for: no run-time choice, no `dyn`.
//!
//! The bound is what the owner checks a claim against and what the firmware readers of the file stop at. A device whose count exceeds [`crate::shaping::track_owners::TRACKS`] (the width of the masks) fails the contract suite of the facet
//! (`tests.rs`), not a run.
mod dn2;
mod dt2;
mod st;

pub use dn2::Dn2Tracks;
pub use dt2::Dt2Tracks;
pub use st::StTracks;

pub trait TracksFacet {
    /// The runtime id (`[digikit] id`) of the device this impl is written for; the owner refuses to start on any other.
    fn device_id() -> u32;
    /// The voice tracks of that device: a claim names a track below this.
    fn count() -> u32;
}

#[cfg(test)]
mod tests;
