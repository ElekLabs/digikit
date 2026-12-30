use super::*;
use dkrt_abi::profiles;

/// `dk_device_track_count` answers with the device's `tracks`, and 0 for a device file that gives none.
#[test]
fn the_track_count_import_reads_the_device_profile() {
    let p = profiles::ALL[0];
    assert_eq!(p.tracks, 16);
    platform::with_profile(p, || assert_eq!(device_track_count(), 16));
    platform::with_profile(dkrt_abi::platform::DeviceProfile { tracks: 0, ..p }, || assert_eq!(device_track_count(), 0));
}
