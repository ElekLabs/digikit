//! What `patchkit gen` takes from the tracks and parts of a device file (`dkdevice-model`): the limits of the tracks, and the owners of
//! the knobs of a digital track.

use crate::error::*;
use dkdevice_model::track::{Kind, PickedBy, DeviceTracks};

/// The tracks and parts of one device, checked for what the firmware side can hold.
#[derive(Debug)]
pub struct TrackFacts {
    device_tracks: DeviceTracks,
    written_sound_tracks: u8,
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

impl TrackFacts {
    pub fn read(device: &str, text: &str) -> Result<TrackFacts> {
        let data = DeviceTracks::from_device_toml(text).map_err(|e| err!("{device}: {e}"))?;
        let written_sound_tracks = data.tracks().written_sound_tracks().ok_or_else(|| {
            err!("{device}: [[track]]: the digital tracks come first: the firmware side holds the written tracks as a count")
        })?;
        Ok(TrackFacts {
            device_tracks: data,
            written_sound_tracks,
        })
    }

    pub fn device_tracks(&self) -> &DeviceTracks {
        &self.device_tracks
    }

    /// The tracks with a sound of their own.
    pub fn sound_tracks(&self) -> u64 {
        u64::from(self.device_tracks.tracks().sound_tracks())
    }

    pub fn digital(&self) -> u32 {
        u32::from(self.device_tracks.tracks().count_of(Kind::Digital))
    }

    /// The tracks `0 .. n` are the ones with a sound that digikit writes.
    pub fn written_sound_tracks(&self) -> u64 {
        u64::from(self.written_sound_tracks)
    }

    /// The FX track, when digikit writes it.
    pub fn written_fx_track(&self) -> Option<u64> {
        let tracks = self.device_tracks.tracks();
        tracks
            .fx_track()
            .filter(|n| tracks.writable(*n))
            .map(u64::from)
    }

    /// The owners of the knobs of a digital track; `None`: the file lists no part of one.
    pub fn knob_owners(&self, device: &str) -> Result<Option<KnobOwners>> {
        let parts = self.device_tracks.parts();
        let mut knobs = KnobOwners {
            machine_owners: 0,
            filter: None,
            common: vec![],
        };
        let mut any = false;
        for owners in parts
            .all()
            .filter(|p| p.is_on(Kind::Digital))
            .flat_map(|p| p.owners())
        {
            any = true;
            let (first, count) = (owners.first(), owners.count());
            match owners.pick() {
                PickedBy::Machine if knobs.machine_owners == 0 && first == 0 => {
                    knobs.machine_owners = count;
                }
                PickedBy::Filter if knobs.filter.is_none() => knobs.filter = Some((first, count)),
                PickedBy::Always => {
                    let end = u16::from(first) + u16::from(count);
                    knobs
                        .common
                        .extend((u16::from(first)..end).filter_map(|o| u8::try_from(o).ok()));
                }
                _ => {
                    return Err(err!(
                        "{device}: [[part]]: the device-knobs service holds one range picked by the machine, from owner 0, and one by the filter"
                    ));
                }
            }
        }
        knobs.common.sort_unstable();
        Ok(any.then_some(knobs))
    }
}

#[cfg(test)]
mod tests;
