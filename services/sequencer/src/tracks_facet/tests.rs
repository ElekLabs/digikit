//! The contract of a `TracksFacet`, generic over the impl and run against each device's.
use super::*;
use crate::shaping::track_owners::TRACKS;
use dkrt_abi::platform::DeviceProfile;

/// What every impl must give, whatever the device.
pub(crate) fn contract<T: TracksFacet>() {
    let profile =
        DeviceProfile::by_id(T::device_id()).expect("the impl names a device the profiles know");
    assert_eq!(
        T::count(),
        profile.tracks,
        "the count is the profile's (device data)"
    );
    assert!(T::count() > 0, "a device has voice tracks");
    assert!(
        T::count() as usize <= TRACKS,
        "the masks of the service are {TRACKS} bits wide"
    );
}

#[test]
fn every_device_impl_meets_the_contract() {
    contract::<Dt2Tracks>();
    contract::<Dn2Tracks>();
    contract::<StTracks>();
}
