//! The LED table of a device (`devices/<name>-leds.toml`): the panel code and the LED of each key. This is the one reader of the table in the generator.
use crate::error::*;
use std::collections::BTreeMap;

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

/// What the table says of the keys that have a name of `[keys] order`.
pub(crate) struct PanelKeys {
    /// The panel code of each key, by its name.
    pub(crate) codes: BTreeMap<String, u64>,
    /// The names of the keys with a proven LED.
    pub(crate) lit: Vec<String>,
}

pub(crate) fn panel_keys(table: &str) -> Result<PanelKeys> {
    #[derive(serde::Deserialize)]
    struct Key {
        code: u64,
        label: String,
        led_name: Option<String>,
    }
    #[derive(serde::Deserialize)]
    struct Table {
        #[serde(default)]
        key: Vec<Key>,
    }
    let table: Table = toml::from_str(table)?;
    let mut keys = PanelKeys {
        codes: BTreeMap::new(),
        lit: vec![],
    };
    for key in table.key {
        let name = crate::stock_keys::logical_key(&key.label).and_then(crate::stock_keys::key_name);
        if let Some(name) = name {
            if key.led_name.is_some() {
                keys.lit.push(name.clone());
            }
            keys.codes.insert(name, key.code);
        }
    }
    Ok(keys)
}

#[cfg(test)]
mod tests;
