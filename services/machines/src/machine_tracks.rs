//! The machines service's own device table: how many tracks can hold one of our machines. Not a field of the shared device profile: only this service reads it.
mod tables;

/// One device's count, from the device files (`[adapter.peer_audio] digital_tracks`, else `[digikit] tracks`).
pub(crate) struct MachineTracks {
    device: u32,
    tracks: u32,
}

/// The tracks 0 to the result minus one of `device` that can hold one of our machines: 16 on the Digitakt II and the Digitone II, the 8 digital tracks of the Syntakt (the other
/// 4 are analog and nothing of ours writes to them). 0 for a device that has no entry: every track is refused.
pub fn of(device: u32) -> u32 {
    tables::DEVICES
        .iter()
        .find(|d| d.device == device)
        .map_or(0, |d| d.tracks)
}
