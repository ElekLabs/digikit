use super::TracksFacet;
use dkrt_abi::profiles::DN2;

/// The tracks of `dn2`, from its profile.
pub struct Dn2Tracks;

impl TracksFacet for Dn2Tracks {
    fn device_id() -> u32 {
        DN2.id
    }
    fn count() -> u32 {
        DN2.tracks
    }
}
