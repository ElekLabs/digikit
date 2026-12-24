//! The machines service's own device table: the facts per device that only this service reads, so they are no fields of the shared device profile. `click_ids` and
//! `machine_tracks` name them.
mod tables;

/// One device's facts, from the device files.
pub(crate) struct ServiceDevice {
    device: u32,
    /// The firmware key id of encoder A's push (encoders B to H follow); 0: the device has none.
    first_encoder: u32,
    /// The tracks that can hold one of our machines, counted from track 0.
    tracks: u32,
}

impl ServiceDevice {
    /// The entry of `device`; one that has none has no click and no track.
    fn of(device: u32) -> &'static ServiceDevice {
        const NONE: ServiceDevice = ServiceDevice {
            device: 0,
            first_encoder: 0,
            tracks: 0,
        };
        tables::DEVICES
            .iter()
            .find(|d| d.device == device)
            .unwrap_or(&NONE)
    }

    pub(crate) fn first_encoder(device: u32) -> u32 {
        Self::of(device).first_encoder
    }

    pub(crate) fn tracks(device: u32) -> u32 {
        Self::of(device).tracks
    }
}
