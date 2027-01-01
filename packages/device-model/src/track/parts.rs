//! [`Parts`]: the parts of the tracks of a device.

use super::Part;

/// The most parts a device lists.
pub const MAX_PARTS: usize = 32;

/// Why a list of parts cannot answer for each knob which part it belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartsError<'a> {
    /// More than [`MAX_PARTS`] parts.
    TooMany,
    /// Two parts have one id.
    DuplicateId(&'a str),
    /// A part has no owner or no kind of track.
    Empty(&'a str),
    /// An owner is in two parts.
    SharedOwner { first: &'a str, second: &'a str },
}

/// The parts of one device. An owner belongs to one part only.
#[derive(Clone, Copy, Debug, Default)]
pub struct Parts<'a> {
    parts: [Option<Part<'a>>; MAX_PARTS],
}

impl<'a> Parts<'a> {
    pub fn build(parts: &[Part<'a>]) -> Result<Parts<'a>, PartsError<'a>> {
        if parts.len() > MAX_PARTS {
            return Err(PartsError::TooMany);
        }
        let mut all = [None; MAX_PARTS];
        for (i, p) in parts.iter().enumerate() {
            if p.owners().is_empty() || p.owners().iter().any(|o| o.count() == 0) {
                return Err(PartsError::Empty(p.id()));
            }
            if !super::Kind::ALL.iter().any(|k| p.is_on(*k)) {
                return Err(PartsError::Empty(p.id()));
            }
            for (j, owners) in p.owners().iter().enumerate() {
                if p.owners()[..j].iter().any(|o| o.overlaps(owners)) {
                    return Err(PartsError::SharedOwner {
                        first: p.id(),
                        second: p.id(),
                    });
                }
                if let Some(other) = parts[..i]
                    .iter()
                    .find(|q| q.owners().iter().any(|o| o.overlaps(owners)))
                {
                    return Err(PartsError::SharedOwner {
                        first: other.id(),
                        second: p.id(),
                    });
                }
            }
            if parts[..i].iter().any(|q| q.id() == p.id()) {
                return Err(PartsError::DuplicateId(p.id()));
            }
            all[i] = Some(*p);
        }
        Ok(Parts { parts: all })
    }

    pub fn all(&self) -> impl Iterator<Item = &Part<'a>> {
        self.parts.iter().flatten()
    }

    /// The part that the knobs of the rows of `owner` belong to.
    pub fn part_of(&self, owner: u8) -> Option<&Part<'a>> {
        self.all()
            .find(|p| p.owners().iter().any(|o| o.holds(owner)))
    }
}

#[cfg(test)]
mod tests;
