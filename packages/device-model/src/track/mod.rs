//! The tracks of a device, and what a track is made of (docs/design/device-model.md).
//!
//! [`Tracks`] says which tracks there are, of which [`Kind`], what each is called and whether digikit may write it. [`Parts`] says which
//! [`Part`] of a track a knob belongs to. A knob is named by the owner number of its stock parameter row ([`OwnerRange`]). Where that row or a
//! track's record lies in the firmware is not here (`ports/`).

mod track_group;
mod kind;
#[cfg(feature = "std")]
mod load;
mod owner_range;
mod part;
mod parts;
#[allow(clippy::module_inception)]
mod track;
mod tracks;

pub use track_group::TrackGroup;
pub use kind::Kind;
#[cfg(feature = "std")]
pub use load::{DeviceTracks, TrackLoadError};
pub use owner_range::{OwnerRange, PickedBy};
pub use part::Part;
pub use parts::{MAX_PARTS, Parts, PartsError};
pub use track::Track;
pub use tracks::{MAX_GROUPS, Tracks, TracksError};
