use super::TracksFacet;
use dkrt_abi::profiles::DT2;

/// The tracks of `dt2`, from its profile.
pub struct Dt2Tracks;

impl TracksFacet for Dt2Tracks {
    fn device_id() -> u32 {
        DT2.id
    }
    fn count() -> u32 {
        DT2.tracks
    }
}
