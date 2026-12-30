//! `ChainPlace`: a number of the device's chain file, as a `limit = "chain:PLACE"` names it.

use patchkit_firmware::chain_numbers::CHAIN_NUMBERS;

/// A place of `[chain.slots]` of `devices/<stem>-chain.toml`, written `slots.<key>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChainPlace {
    place: &'static str,
    number: &'static str,
}

impl ChainPlace {
    /// The place written `text` (`slots.total`).
    pub fn parse(text: &str) -> Option<ChainPlace> {
        CHAIN_NUMBERS
            .iter()
            .find(|(place, _)| *place == text)
            .map(|&(place, number)| ChainPlace { place, number })
    }

    /// The place as a manifest writes it.
    pub fn name(self) -> &'static str {
        self.place
    }

    /// The name of the number in the device's profile: what the flashed image holds it under.
    pub fn number(self) -> &'static str {
        self.number
    }

    /// Every place a manifest can name.
    pub fn all_names() -> Vec<&'static str> {
        CHAIN_NUMBERS.iter().map(|(place, _)| *place).collect()
    }
}
