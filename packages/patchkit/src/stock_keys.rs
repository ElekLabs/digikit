//! `StockKeys`: the stock key combinations of each device, read from `devices/<device>-keys.toml` (docs/plans/shortcuts.md section 6). The one reader of those files: the
//! key groups a module's `[[shortcut]]` press can name (`group:track`) and the check of a declared binding against the combinations the firmware already uses.
//!
//! A key label of the files (`TRIG 1`, `FUNC`, `TRIG` for the page key) names a logical key by [`logical_key`]; a label no logical key has (an encoder turn, a push, a key the
//! SDK does not name) can never clash with a module's binding, so the check leaves it out.

use crate::error::*;
use dkrt_sdk::key_pair::KeyPair;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Group {
    name: String,
    keys: Vec<String>,
}

#[derive(Deserialize)]
struct Combo {
    hold: Vec<String>,
    press: String,
    action: String,
    context: String,
}

#[derive(Deserialize, Default)]
struct File {
    #[serde(default)]
    group: Vec<Group>,
    #[serde(default)]
    combo: Vec<Combo>,
}

/// How firmly a stock combination blocks a binding: a global one is always active, a page or mode one only in that view (shortcuts have no view context yet).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Hard,
    Soft,
}

/// A declared binding that takes a stock combination.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash {
    pub device: String,
    pub severity: Severity,
    /// What the stock combination does, as the keys file says.
    pub stock_action: String,
    /// `global`, `page:<PAGE>` or `mode:<MODE>`.
    pub context: String,
}

/// The logical key number (1 to the count of `[keys] order`) of a key label: the label without spaces in upper case, `TRIG` (the page key) as `PAGE_TRIG`. `None` when the SDK
/// names no such key.
pub fn logical_key(label: &str) -> Option<u8> {
    let name: String = label
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_uppercase();
    let name = if name == "TRIG" { "PAGE_TRIG" } else { &name };
    let order = crate::sdkgen::key_order();
    order.iter().position(|n| n == name).map(|i| (i + 1) as u8)
}

/// The name of logical key `key` (the `DK_KEY_<NAME>` suffix).
pub fn key_name(key: u8) -> Option<String> {
    let order = crate::sdkgen::key_order();
    order.get(usize::from(key).checked_sub(1)?).cloned()
}

struct DeviceKeys {
    /// The id the runtime reports for the device (`[digikit] id` of `devices/<device>.toml`).
    runtime_id: u32,
    groups: BTreeMap<String, Vec<String>>,
    combos: Vec<Combo>,
}

/// The keys files of the devices, by short name (`dt2`).
pub struct StockKeys {
    devices: BTreeMap<String, DeviceKeys>,
}

impl StockKeys {
    /// From `(short name, runtime id, text of the keys file)` triples.
    pub fn from_texts(items: &[(&str, u32, &str)]) -> Result<StockKeys> {
        let mut devices = BTreeMap::new();
        for (short, runtime_id, text) in items {
            let f: File =
                toml::from_str(text).map_err(|e| err!("devices keys file of {short}: {e}"))?;
            let groups = f.group.into_iter().map(|g| (g.name, g.keys)).collect();
            devices.insert(
                short.to_string(),
                DeviceKeys {
                    runtime_id: *runtime_id,
                    groups,
                    combos: f.combo,
                },
            );
        }
        Ok(StockKeys { devices })
    }

    /// Every `<device>-keys.toml` of `dir`; the device's short name is the `[device] short` of its sibling `<device>.toml`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load(dir: &std::path::Path) -> Result<StockKeys> {
        #[derive(Deserialize)]
        struct DeviceHead {
            short: String,
        }
        #[derive(Deserialize)]
        struct DigikitHead {
            id: u32,
        }
        #[derive(Deserialize)]
        struct DeviceFile {
            device: DeviceHead,
            digikit: DigikitHead,
        }
        let mut texts: Vec<(String, u32, String)> = vec![];
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .map_err(|e| err!("{}: {e}", dir.display()))?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .collect();
        paths.sort();
        for p in paths {
            let Some(stem) = p
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_suffix("-keys.toml"))
            else {
                continue;
            };
            let read = |path: &std::path::Path| {
                std::fs::read_to_string(path).map_err(|e| err!("{}: {e}", path.display()))
            };
            let head: DeviceFile = toml::from_str(&read(&dir.join(format!("{stem}.toml")))?)
                .map_err(|e| err!("{stem}.toml: {e}"))?;
            texts.push((head.device.short, head.digikit.id, read(&p)?));
        }
        let items: Vec<(&str, u32, &str)> = texts
            .iter()
            .map(|(s, id, t)| (s.as_str(), *id, t.as_str()))
            .collect();
        StockKeys::from_texts(&items)
    }

    /// The files this crate was built with (for a build with no file system, the browser's).
    pub fn embedded() -> StockKeys {
        StockKeys::from_texts(&[
            (
                "dt2",
                1,
                include_str!("../../../devices/digitakt-ii-keys.toml"),
            ),
            (
                "dn2",
                2,
                include_str!("../../../devices/digitone-ii-keys.toml"),
            ),
            ("st", 3, include_str!("../../../devices/syntakt-keys.toml")),
        ])
        .expect("the keys files parse")
    }

    pub fn has_device(&self, short: &str) -> bool {
        self.devices.contains_key(short)
    }

    /// The id the runtime reports for `device`.
    pub fn runtime_id(&self, device: &str) -> Option<u32> {
        self.devices.get(device).map(|d| d.runtime_id)
    }

    /// The key labels of group `name` on `device`.
    pub fn group(&self, device: &str, name: &str) -> Option<&[String]> {
        self.devices
            .get(device)?
            .groups
            .get(name)
            .map(Vec::as_slice)
    }

    /// The logical keys a hold or press entry of a combination names: a label, or `group:<name>`; empty for what no logical key names (`turn:...`, an encoder).
    fn keys_of(&self, device: &DeviceKeys, entry: &str) -> Vec<u8> {
        match entry.strip_prefix("group:") {
            Some(name) => device
                .groups
                .get(name)
                .map(|g| g.iter().filter_map(|l| logical_key(l)).collect())
                .unwrap_or_default(),
            None => logical_key(entry).into_iter().collect(),
        }
    }

    /// The stock combinations of `device` that a binding with `keys` takes: a combination holds the binding's hold key (with any other keys) and presses a key of its press range.
    /// A global combination is a hard clash, a page or mode one a soft clash.
    pub fn clashes(&self, device: &str, keys: &KeyPair) -> Vec<Clash> {
        let Some(d) = self.devices.get(device) else {
            return vec![];
        };
        d.combos
            .iter()
            .filter(|c| {
                c.hold
                    .iter()
                    .any(|h| self.keys_of(d, h).contains(&keys.hold()))
                    && self
                        .keys_of(d, &c.press)
                        .iter()
                        .any(|k| keys.press().contains(u32::from(*k)).is_some())
            })
            .map(|c| Clash {
                device: device.to_string(),
                severity: if c.context == "global" {
                    Severity::Hard
                } else {
                    Severity::Soft
                },
                stock_action: c.action.clone(),
                context: c.context.clone(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dkrt_sdk::key_range::KeyRange;

    const KEYS: &str = r#"
[[group]]
name = "track"
keys = ["TRIG 1", "TRIG 2", "TRIG 3"]

[[combo]]
hold = ["NO"]
press = "TRIG 2"
action = "does a thing"
context = "global"

[[combo]]
hold = ["NO", "group:track"]
press = "YES"
action = "page thing"
context = "page:FX"

[[combo]]
hold = ["FUNC"]
press = "group:track"
action = "other hold key"
context = "global"

[[combo]]
hold = ["NO"]
press = "turn:ENCODER A"
action = "an encoder turn"
context = "global"
"#;

    fn stock() -> StockKeys {
        StockKeys::from_texts(&[("dt2", 1, KEYS)]).unwrap()
    }

    fn binding(hold: &str, first: &str, count: u8) -> KeyPair {
        KeyPair::new(
            logical_key(hold).unwrap(),
            KeyRange::new(logical_key(first).unwrap(), count),
        )
    }

    #[test]
    fn a_label_names_the_logical_key_the_sdk_numbers() {
        assert_eq!(logical_key("TRIG 1"), logical_key("TRIG1"));
        assert_eq!(logical_key("trk"), logical_key("TRK"));
        assert_eq!(logical_key("TRIG"), logical_key("PAGE_TRIG"));
        assert!(logical_key("TRIG1").is_some_and(|k| k > 1));
        assert_eq!(logical_key("ENCODER A push"), None);
        assert_eq!(logical_key("turn:ENCODER A"), None);
    }

    #[test]
    fn a_global_stock_combination_is_a_hard_clash_and_a_page_one_a_soft_clash() {
        // NO held, a track key pressed: the global NO + TRIG 2 and, as NO is in the second combination's hold, nothing else (its press is YES)
        let clashes = stock().clashes("dt2", &binding("NO", "TRIG1", 3));
        assert_eq!(clashes.len(), 1);
        assert_eq!(clashes[0].severity, Severity::Hard);
        assert_eq!(clashes[0].stock_action, "does a thing");
        // NO held, YES pressed: only the page combination, soft
        let clashes = stock().clashes("dt2", &binding("NO", "YES", 1));
        assert_eq!(clashes.len(), 1);
        assert_eq!(clashes[0].severity, Severity::Soft);
        assert_eq!(clashes[0].context, "page:FX");
    }

    #[test]
    fn a_binding_that_holds_another_key_or_presses_outside_a_stock_press_has_no_clash() {
        let s = stock();
        assert!(s.clashes("dt2", &binding("TRK", "TRIG1", 3)).is_empty());
        assert!(s.clashes("dt2", &binding("NO", "PLAY", 1)).is_empty());
        assert!(
            s.clashes("dt2", &binding("NO", "TRIG3", 1)).is_empty(),
            "TRIG 3 is not the pressed key of NO's combination (TRIG 2)"
        );
        assert!(s.clashes("other", &binding("NO", "TRIG1", 3)).is_empty());
    }

    #[test]
    fn a_hold_in_a_group_of_a_stock_hold_list_clashes_with_its_press() {
        // hold TRIG 1 (a member of the group the stock combination holds), press YES
        let clashes = stock().clashes("dt2", &binding("TRIG1", "YES", 1));
        assert_eq!(clashes.len(), 1);
        assert_eq!(clashes[0].stock_action, "page thing");
    }
}
