//! The numbers of a device's chain file that are numbers of the device too: the effect places. `[chain.slots]` of `devices/<stem>-chain.toml` is their one
//! home; the profile of the device carries them under the names the flashed image reads.

use crate::error::*;
use dkdevice_model::chain::{ChainData, Route};

/// (the place as a `limit = "chain:PLACE"` writes it, the name of the number in the device's profile).
pub const CHAIN_NUMBERS: [(&str, &str); 2] =
    [("slots.total", "fx_slots"), ("slots.send", "send_slots")];

/// The numbers of the chain file `text`, by the names of [`CHAIN_NUMBERS`].
pub fn chain_numbers(text: &str) -> Result<Vec<(&'static str, u64)>> {
    let data = ChainData::from_chain_toml(text).map_err(|e| err!("{e}"))?;
    let slots = data.chain().map_err(|e| err!("{e}"))?.slots();
    Ok(CHAIN_NUMBERS
        .iter()
        .map(|&(place, name)| {
            let n = match place {
                "slots.total" => slots.total(),
                _ => slots.limit(Route::Send),
            };
            (name, u64::from(n))
        })
        .collect())
}

#[cfg(test)]
mod tests;
