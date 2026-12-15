use super::TracksFacet;
use dkrt_abi::profiles::ST;

/// The tracks of `st`, from its profile.
pub struct StTracks;

impl TracksFacet for StTracks {
    fn device_id() -> u32 {
        ST.id
    }
    fn count() -> u32 {
        ST.tracks
    }
}
