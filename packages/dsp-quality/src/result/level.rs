//! The four levels.

use serde::{Deserialize, Serialize};

/// Lowest first. A module reaches a level when it passes it and every level under it.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub(crate) enum Level {
    Safe,
    Clean,
    Smooth,
    Specified,
}

impl Level {
    pub(crate) const ALL: [Self; 4] = [Self::Safe, Self::Clean, Self::Smooth, Self::Specified];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Safe => "Safe",
            Self::Clean => "Clean",
            Self::Smooth => "Smooth",
            Self::Specified => "Specified",
        }
    }
}
