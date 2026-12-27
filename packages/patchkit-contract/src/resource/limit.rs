//! `Limit`: where the capacity of a resource comes from, as its one declaration writes it, and where the number is read at run time.

use crate::resource::chain_place::ChainPlace;
use crate::resource::device_limits::DeviceLimits;
use patchkit_firmware::devdata::DERIVED_PROFILE_KEYS;
use serde::Deserialize;
use std::fmt;

/// `limit` (and `scale`) of a `[[service.resource]]`: a number, `"device:NAME"` or `"chain:PLACE"`. An author says which number it is; where the file
/// reads it at run time is [`Limit::source`].
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Written")]
pub enum Limit {
    /// A number in the manifest.
    Number(u64),
    /// A number of the device: a key of its `[limits]` or `[digikit]`, or a platform table of its image.
    Device(String),
    /// A number of the device's chain file.
    Chain(ChainPlace),
}

/// Where the number of a pool is read at run time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source<'a> {
    /// The manifest's own number.
    Number(u64),
    /// The capacity of the platform table of this name in the flashed image.
    Table(&'a str),
    /// The number of this name in the profile of the flashed image.
    Profile(&'a str),
    /// The device's number of this name, written into the file when it is packed for the device.
    Packed(&'a str),
}

impl Limit {
    /// Where the number is read. The image stays the truth for a flashed device, so the order is: the platform table of that name (`tables`), else the
    /// image's profile, else the packed file. A name with a dot is a resource's own number, which no flashed image holds under that name, and a derived
    /// number (`DERIVED_PROFILE_KEYS`) is computed by patchkit: both are written into the file. A resource's own name that is also a table's is in two
    /// places, which is refused.
    pub fn source<'a>(&'a self, tables: &[&str]) -> crate::error::Result<Source<'a>> {
        Ok(match self {
            Limit::Number(n) => Source::Number(*n),
            Limit::Chain(place) => Source::Profile(place.number()),
            Limit::Device(name) if tables.contains(&name.as_str()) => {
                if name.contains('.') {
                    return Err(err!(
                        "`device:{name}` is in two places: a platform table and a resource's own number"
                    ));
                }
                Source::Table(name)
            }
            Limit::Device(name)
                if name.contains('.') || DERIVED_PROFILE_KEYS.contains(&name.as_str()) =>
            {
                Source::Packed(name)
            }
            Limit::Device(name) => Source::Profile(name),
        })
    }

    /// The number of this limit on the device `numbers`; none for a table the device's numbers do not size by that name.
    pub fn on(&self, numbers: &DeviceLimits) -> Option<u64> {
        match self {
            Limit::Number(n) => Some(*n),
            Limit::Device(name) => numbers.find(name),
            Limit::Chain(place) => numbers.find(place.number()),
        }
    }
}

impl fmt::Display for Limit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Limit::Number(n) => write!(f, "{n}"),
            Limit::Device(name) => write!(f, "device:{name}"),
            Limit::Chain(place) => write!(f, "chain:{}", place.name()),
        }
    }
}

/// The TOML value before it is read.
#[derive(Deserialize)]
#[serde(untagged)]
enum Written {
    Number(u64),
    Text(String),
}

impl TryFrom<Written> for Limit {
    type Error = String;

    fn try_from(written: Written) -> Result<Limit, String> {
        let text = match written {
            Written::Number(n) => return Ok(Limit::Number(n)),
            Written::Text(t) => t,
        };
        if let Some(name) = text.strip_prefix("device:") {
            if valid_number_name(name) {
                return Ok(Limit::Device(name.to_string()));
            }
        } else if let Some(place) = text.strip_prefix("chain:") {
            return ChainPlace::parse(place).map(Limit::Chain).ok_or_else(|| {
                format!(
                    "limit {text:?}: the chain's places are {}",
                    ChainPlace::all_names().join(", ")
                )
            });
        }
        Err(format!(
            "limit {text:?} is not a number, \"device:NAME\" or \"chain:PLACE\""
        ))
    }
}

/// A number's name: lowercase words with `_`, at most one `.` between the owner and the resource.
fn valid_number_name(name: &str) -> bool {
    name.split('.').count() <= 2
        && name.split('.').all(|w| {
            w.bytes().next().is_some_and(|c| c.is_ascii_lowercase())
                && w.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
        })
}

#[cfg(test)]
mod tests;
