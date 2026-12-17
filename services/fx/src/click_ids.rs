//! The fx service's own device table: the click id of encoder A's push for each device. Not a field of the shared device profile: the machines service keeps its own copy.
mod tables;

/// One device's click ids, from the device files (`[input.keys] ENC1` or `[input.click] first_encoder`).
pub(crate) struct ClickIds {
    device: u32,
    first_encoder: u32,
}

/// The firmware key id of encoder A's push on `device` (encoders B to H follow); 0: the device has none (or no entry).
pub(crate) fn first_encoder(device: u32) -> u32 {
    tables::DEVICES
        .iter()
        .find(|d| d.device == device)
        .map_or(0, |d| d.first_encoder)
}
