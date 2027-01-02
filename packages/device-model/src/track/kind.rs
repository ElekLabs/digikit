//! [`Kind`]: what makes a track's sound.

/// What makes the sound of a track.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A sound of its own, made by the digital voices.
    Digital,
    /// A sound of its own, made by analog hardware. digikit never writes it, and no device file can change that.
    Analog,
    /// The track that holds the effects. The device file says whether digikit writes it.
    Fx,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Digital, Kind::Analog, Kind::Fx];

    pub fn from_name(name: &str) -> Option<Kind> {
        match name {
            "digital" => Some(Kind::Digital),
            "analog" => Some(Kind::Analog),
            "fx" => Some(Kind::Fx),
            _ => None,
        }
    }

    /// Whether a track of this kind has a sound of its own (all but the FX track).
    pub const fn has_sound(self) -> bool {
        !matches!(self, Kind::Fx)
    }
}
