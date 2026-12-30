//! The machines service's own device table: the facts per device that only this service reads, so they are no fields of the shared device profile: the encoder click
//! ids, the words of the sound a machine can use beside its knobs, and the knob position that is the level.
mod tables;

/// One device's facts, from the device files.
pub(crate) struct ServiceDevice {
    device: u32,
    /// The firmware key id of encoder A's push (encoders B to H follow); 0: the device has none.
    first_encoder: u32,
    /// The words of a track's sound with no knob position that a machine can use (finding 253); empty: none.
    native_words: &'static [u8],
    /// The knob position whose word the stock firmware reads as the track's level, where the machine row names no level code; 0: none.
    level_knob: u8,
}

impl ServiceDevice {
    /// The entry of `device`; one that has none has no click.
    fn of(device: u32) -> &'static ServiceDevice {
        const NONE: ServiceDevice = ServiceDevice {
            device: 0,
            first_encoder: 0,
            native_words: &[],
            level_knob: 0,
        };
        tables::DEVICES
            .iter()
            .find(|d| d.device == device)
            .unwrap_or(&NONE)
    }

    pub(crate) fn first_encoder(device: u32) -> u32 {
        Self::of(device).first_encoder
    }

    pub(crate) fn native_words(device: u32) -> &'static [u8] {
        Self::of(device).native_words
    }

    pub(crate) fn level_knob(device: u32) -> Option<u32> {
        Some(u32::from(Self::of(device).level_knob)).filter(|&knob| knob != 0)
    }
}
