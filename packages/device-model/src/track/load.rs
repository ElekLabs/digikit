//! The loader of the `[[track]]` and `[[part]]` tables of a device file (std only).

use super::{Kind, OwnerRange, Part, Parts, PickedBy, TrackGroup, Tracks};
use serde::Deserialize;
use std::fmt;

/// Why the tracks or parts of a device file did not load.
#[derive(Debug)]
pub enum TrackLoadError {
    /// The file or a table is not valid TOML of the expected shape.
    Toml(String),
    /// A word that is not in its closed set (`what` names the key).
    Word { what: &'static str, value: String },
    /// A `writes` key where the kind of the track decides, or none where the device file must say.
    Writes(&'static str),
    /// The groups are not the tracks of a device.
    Tracks(String),
    /// The parts cannot answer for each knob.
    Parts(String),
}

impl fmt::Display for TrackLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TrackLoadError::Toml(e) => write!(f, "[[track]], [[part]]: {e}"),
            TrackLoadError::Word { what, value } => write!(f, "{what} \"{value}\" is not known"),
            TrackLoadError::Writes(e) => write!(f, "[[track]] {e}"),
            TrackLoadError::Tracks(e) => write!(f, "[[track]]: {e}"),
            TrackLoadError::Parts(e) => write!(f, "[[part]]: {e}"),
        }
    }
}

impl std::error::Error for TrackLoadError {}

#[derive(Deserialize)]
struct File {
    #[serde(default)]
    track: Vec<TrackRow>,
    #[serde(default)]
    part: Vec<PartRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TrackRow {
    kind: String,
    count: Option<u8>,
    name: String,
    writes: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartRow {
    id: String,
    tracks: Vec<String>,
    owners: Vec<OwnerRangeRow>,
    sound_knobs: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OwnerRangeRow {
    first: u8,
    count: Option<u8>,
    by: Option<String>,
}

#[derive(Debug)]
struct OwnedGroup(Kind, u8, String, bool);
#[derive(Debug)]
struct OwnedPart(String, Vec<Kind>, Vec<OwnerRange>, bool);

fn kind(value: &str) -> Result<Kind, TrackLoadError> {
    Kind::from_name(value).ok_or_else(|| TrackLoadError::Word {
        what: "track kind",
        value: value.to_string(),
    })
}

fn group(row: TrackRow) -> Result<OwnedGroup, TrackLoadError> {
    let kind = kind(&row.kind)?;
    let writes = match (kind, row.writes) {
        (Kind::Fx, Some(writes)) => writes,
        (Kind::Fx, None) => {
            return Err(TrackLoadError::Writes(
                "the FX track says writes = true or false",
            ));
        }
        (_, Some(_)) => {
            return Err(TrackLoadError::Writes(
                "writes belongs to the FX track only",
            ));
        }
        (kind, None) => kind == Kind::Digital,
    };
    if kind == Kind::Fx && row.count.is_some() {
        return Err(TrackLoadError::Tracks(
            "there is one FX track: no count".into(),
        ));
    }
    let count = row.count.unwrap_or(u8::from(kind == Kind::Fx));
    Ok(OwnedGroup(kind, count, row.name, writes))
}

fn part(row: PartRow) -> Result<OwnedPart, TrackLoadError> {
    let kinds = row
        .tracks
        .iter()
        .map(|t| kind(t))
        .collect::<Result<_, _>>()?;
    let mut owners = vec![];
    for o in row.owners {
        let pick = match &o.by {
            None => PickedBy::Always,
            Some(by) => PickedBy::from_name(by).ok_or_else(|| TrackLoadError::Word {
                what: "part owners by",
                value: by.clone(),
            })?,
        };
        owners.push(OwnerRange::new(o.first, o.count.unwrap_or(1), pick));
    }
    Ok(OwnedPart(row.id, kinds, owners, row.sound_knobs))
}

/// The tracks and parts of one device file, read and with their words resolved. A file without the tables describes no track.
#[derive(Debug, Default)]
pub struct DeviceTracks {
    groups: Vec<OwnedGroup>,
    parts: Vec<OwnedPart>,
}

impl DeviceTracks {
    pub fn from_device_toml(text: &str) -> Result<DeviceTracks, TrackLoadError> {
        let file: File = toml::from_str(text).map_err(|e| TrackLoadError::Toml(e.to_string()))?;
        let data = DeviceTracks {
            groups: file
                .track
                .into_iter()
                .map(group)
                .collect::<Result<_, _>>()?,
            parts: file.part.into_iter().map(part).collect::<Result<_, _>>()?,
        };
        data.build_tracks()?;
        data.build_parts()?;
        Ok(data)
    }

    fn build_tracks(&self) -> Result<Tracks<'_>, TrackLoadError> {
        let groups: Vec<TrackGroup<'_>> = self
            .groups
            .iter()
            .map(|g| match g.0 {
                Kind::Digital => TrackGroup::digital(g.1, &g.2),
                Kind::Analog => TrackGroup::analog(g.1, &g.2),
                Kind::Fx => TrackGroup::fx(&g.2, g.3),
            })
            .collect();
        Tracks::build(&groups).map_err(|e| TrackLoadError::Tracks(format!("{e:?}")))
    }

    fn build_parts(&self) -> Result<Parts<'_>, TrackLoadError> {
        let parts: Vec<Part<'_>> = self
            .parts
            .iter()
            .map(|p| Part::new(&p.0, &p.1, &p.2, p.3))
            .collect();
        Parts::build(&parts).map_err(|e| TrackLoadError::Parts(format!("{e:?}")))
    }

    /// The tracks, which borrow their names from this value.
    pub fn tracks(&self) -> Tracks<'_> {
        self.build_tracks().expect("the loader built these tracks")
    }

    /// The parts of the tracks, which borrow their ids from this value.
    pub fn parts(&self) -> Parts<'_> {
        self.build_parts().expect("the loader built these parts")
    }
}

#[cfg(test)]
mod tests;
