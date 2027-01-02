//! What `patchkit gen` takes from the tracks and parts of a device file (`dkdevice-model`): the limits of the tracks, and the owners of
//! the knobs of a digital track.

use crate::error::*;
use dkdevice_model::track::{DeviceTracks, Kind, PickedBy, Track, Tracks};

/// The digital voices of the peer's frame (`PeerFrame.voice`, ports/fw/peer.toml; `runtime/platform/peer-audio` asserts it in C). A
/// device with `[capabilities] dsp = "peer"` makes its other voices with analog hardware.
const PEER_FRAME_VOICES: u8 = 8;

/// The tracks and parts of one device, checked for what the firmware side can hold.
#[derive(Debug)]
pub struct TrackFacts {
    device_tracks: DeviceTracks,
    machine_tracks: u8,
}

/// The owners of the knobs of a digital track, by what picks them (the shape of `KnobFacts` of the device-knobs service).
#[derive(Debug, PartialEq, Eq)]
pub struct KnobOwners {
    /// The owners below this are the machine types.
    pub machine_owners: u8,
    /// The owner of filter type 0 and the number of types; `None`: no owner per filter type.
    pub filter: Option<(u8, u8)>,
    /// The owners that every digital track has, in order.
    pub common: Vec<u8>,
}

/// What the capability of a peer DSP says against the tracks: no data line may make digikit write the analog hardware.
fn check_against_peer(device: &str, tracks: &Tracks<'_>) -> Result<()> {
    let digital = tracks.count_of(Kind::Digital);
    if digital > PEER_FRAME_VOICES {
        return Err(err!(
            "{device}: [[track]]: {digital} digital tracks, but the peer makes {PEER_FRAME_VOICES} digital voices (PeerFrame, ports/fw/peer.toml): the other tracks are analog, and digikit never writes them"
        ));
    }
    if tracks.all().any(|t| t.kind() == Kind::Fx && t.writable()) {
        return Err(err!(
            "{device}: [[track]]: writes = true on the FX track of a device with a peer DSP: its effects are partly analog, and digikit never writes them"
        ));
    }
    Ok(())
}

impl TrackFacts {
    /// `peer_dsp`: `[capabilities] dsp = "peer"`.
    pub fn read(device: &str, text: &str, peer_dsp: bool) -> Result<TrackFacts> {
        let data = DeviceTracks::from_device_toml(text).map_err(|e| err!("{device}: {e}"))?;
        let tracks = data.tracks();
        if peer_dsp {
            check_against_peer(device, &tracks)?;
        }
        // the firmware side holds the tracks that can hold a machine as a count from track 0
        let written = |t: &Track<'_>| t.kind().has_sound() && t.writable();
        let first = tracks.all().take_while(written).count();
        let machine_tracks = u8::try_from(first)
            .ok()
            .filter(|_| first == tracks.all().filter(written).count())
            .ok_or_else(|| {
                err!("{device}: [[track]]: the digital tracks come first: the firmware side holds the written tracks as a count")
            })?;
        Ok(TrackFacts {
            device_tracks: data,
            machine_tracks,
        })
    }

    pub fn device_tracks(&self) -> &DeviceTracks {
        &self.device_tracks
    }

    /// How many tracks have a sound of their own.
    pub fn sound_count(&self) -> u64 {
        let tracks = self.device_tracks.tracks();
        tracks.all().filter(|t| t.kind().has_sound()).count() as u64
    }

    pub fn digital_count(&self) -> u32 {
        u32::from(self.device_tracks.tracks().count_of(Kind::Digital))
    }

    /// The tracks `0 .. n` can hold a run-time machine: those with a sound that digikit writes.
    pub fn machine_tracks(&self) -> u64 {
        u64::from(self.machine_tracks)
    }

    /// The FX track, when digikit writes it.
    pub fn written_fx_track(&self) -> Option<u8> {
        self.device_tracks
            .tracks()
            .all()
            .find(|t| t.kind() == Kind::Fx && t.writable())
            .map(|t| t.number())
    }

    /// The owners of the knobs of a sound on a digital track; `None`: the file lists no such part.
    pub fn knob_owners(&self, device: &str) -> Result<Option<KnobOwners>> {
        let parts = self.device_tracks.parts();
        let mut knobs = KnobOwners {
            machine_owners: 0,
            filter: None,
            common: vec![],
        };
        let mut any = false;
        for (part, owners) in parts
            .all()
            .filter(|p| p.is_on(Kind::Digital) && p.has_sound_knobs())
            .flat_map(|p| p.owners().iter().map(move |o| (p.id(), o)))
        {
            any = true;
            let (first, count) = (owners.first(), owners.count());
            let refused = |what: &str| {
                Err(err!(
                    "{device}: [[part]] {part}: {what}: `KnobFacts` of services/device-knobs holds one; extend it, `rust_knob_facts` (devgen.rs) and [sound_knobs]"
                ))
            };
            match owners.pick() {
                PickedBy::Machine if knobs.machine_owners != 0 => {
                    return refused("a second range picked by the machine type");
                }
                PickedBy::Machine if first != 0 => {
                    return refused(
                        "a range picked by the machine type that does not start at owner 0",
                    );
                }
                PickedBy::Machine => knobs.machine_owners = count,
                PickedBy::Filter if knobs.filter.is_some() => {
                    return refused("a second range picked by the filter type");
                }
                PickedBy::Filter => knobs.filter = Some((first, count)),
                PickedBy::Always => {
                    let end = u16::from(first) + u16::from(count);
                    knobs
                        .common
                        .extend((u16::from(first)..end).filter_map(|o| u8::try_from(o).ok()));
                }
            }
        }
        knobs.common.sort_unstable();
        Ok(any.then_some(knobs))
    }
}

#[cfg(test)]
mod tests;
