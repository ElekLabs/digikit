//! [`Proof`]: what a fact of the topology rests on.

/// The maker's manual says what is meant, the firmware what happens: where the two differ, the firmware wins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Proof {
    /// Read from the firmware.
    #[default]
    Firmware,
    /// Said by the device's manual, not yet read from the firmware.
    Manual,
    /// Neither: drawn as unproven.
    Neither,
}

impl Proof {
    /// The word of a chain file and of the generated file.
    pub fn name(self) -> &'static str {
        match self {
            Proof::Firmware => "firmware",
            Proof::Manual => "manual",
            Proof::Neither => "none",
        }
    }

    pub fn from_name(word: &str) -> Option<Proof> {
        [Proof::Firmware, Proof::Manual, Proof::Neither]
            .into_iter()
            .find(|p| p.name() == word)
    }
}
