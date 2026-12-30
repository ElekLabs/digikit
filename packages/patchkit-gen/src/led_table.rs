//! The LED table of a device (`devices/<name>-leds.toml`): the id the firmware's LED calls take for an LED that is proven.
use crate::error::*;

/// The id of the LED that the firmware's LED-name table calls `name`: its index plus 1 (finding 250). 0 when no key of the table has that LED proven.
pub(crate) fn led_id(table: &str, name: &str) -> Result<u64> {
    let table: toml::Table = toml::from_str(table)?;
    let keys = table.get("key").and_then(|k| k.as_array());
    let key = keys
        .into_iter()
        .flatten()
        .find(|key| key.get("led_name").and_then(|n| n.as_str()) == Some(name));
    let Some(key) = key else {
        return Ok(0);
    };
    match key.get("led").and_then(|l| l.as_integer()) {
        Some(index) if index >= 0 => Ok(index as u64 + 1),
        _ => Err(err!("the LED table names {name} with no LED index")),
    }
}

#[cfg(test)]
mod tests;
