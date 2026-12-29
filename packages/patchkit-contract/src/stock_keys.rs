//! `StockKeys`: the stock key combinations of each device, read from `devices/<device>-keys.toml` (docs/plans/shortcuts.md section 6). The one reader of those files: the
//! key groups of a device (`group_range`, which `patchkit gen` writes into the device profile for the runtime) and the check of a declared binding against the combinations the firmware already uses.
//!
//! A key label of the files (`TRIG 1`, `FUNC`, `TRIG` for the page key) names a logical key by [`logical_key`], or as the device prints it (`[input.key_labels]` of the
//! device file: `SYN`, `LFO`). A label no logical key has (an encoder turn, a push, a key the SDK does not name) can never clash with a module's binding, so the check leaves
//! it out.

use crate::error::*;
use dkrt_sdk::key_pair::KeyPair;
use dkrt_sdk::key_range::KeyRange;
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
    /// Presses in a row (a double press is 2).
    #[serde(default = "one")]
    count: u32,
    /// What the user reads for the combination; `global_chords` needs it.
    name: Option<String>,
}

fn one() -> u32 {
    1
}

/// The longest `name`: the confirm shows `USED BY <name>` on one line of the screen.
const NAME_MAX: usize = 14;

/// A combination that acts everywhere on stock: any key of `hold` held, a key of `press` pressed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StockChord {
    pub hold: KeyRange,
    pub press: KeyRange,
    pub name: String,
}

/// `keys` as ranges of consecutive logical keys.
fn ranges(mut keys: Vec<u8>) -> Vec<KeyRange> {
    keys.sort_unstable();
    keys.dedup();
    let mut out: Vec<(u8, u8)> = vec![];
    for k in keys {
        match out.last_mut() {
            Some((first, count)) if *first + *count == k => *count += 1,
            _ => out.push((k, 1)),
        }
    }
    out.into_iter()
        .map(|(first, count)| KeyRange::new(first, count))
        .collect()
}

/// Is every key of `inner` a key of `outer`?
fn covers(outer: &KeyRange, inner: &KeyRange) -> bool {
    (0..u32::from(inner.count()))
        .filter_map(|i| inner.key(i))
        .all(|k| outer.contains(u32::from(k)).is_some())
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
    /// What the panel prints, to the logical name: `[input.key_labels]` of the device file, turned round.
    printed: BTreeMap<String, String>,
}

impl DeviceKeys {
    /// The logical key of a label of the keys file: as the device prints it, else by its name.
    fn key(&self, label: &str) -> Option<u8> {
        logical_key(self.printed.get(label).map_or(label, String::as_str))
    }
}

/// The keys files of the devices, by short name.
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
                    printed: BTreeMap::new(),
                },
            );
        }
        Ok(StockKeys { devices })
    }

    /// Every `<device>-keys.toml` among `files` (`(file name, text)` pairs of the device directory); the device's short name and runtime
    /// id are the `[device] short` and `[digikit] id` of its sibling `<device>.toml`, and its `[input.key_labels]` say what the labels name.
    pub fn from_files(files: &[(&str, &str)]) -> Result<StockKeys> {
        #[derive(Deserialize)]
        struct DeviceHead {
            short: String,
        }
        #[derive(Deserialize)]
        struct DigikitHead {
            id: u32,
        }
        #[derive(Deserialize, Default)]
        struct InputHead {
            #[serde(default)]
            key_labels: BTreeMap<String, String>,
        }
        #[derive(Deserialize)]
        struct DeviceFile {
            device: DeviceHead,
            digikit: DigikitHead,
            #[serde(default)]
            input: InputHead,
        }
        let mut items: Vec<(String, u32, &str)> = vec![];
        let mut printed = vec![];
        for (name, text) in files {
            let Some(stem) = name.strip_suffix("-keys.toml") else {
                continue;
            };
            let sibling = format!("{stem}.toml");
            let (_, device) = files
                .iter()
                .find(|(n, _)| *n == sibling)
                .ok_or_else(|| err!("{name}: no {sibling} beside it"))?;
            let head: DeviceFile = toml::from_str(device).map_err(|e| err!("{sibling}: {e}"))?;
            let labels = head.input.key_labels.into_iter().map(|(n, l)| (l, n));
            printed.push((head.device.short.clone(), labels.collect()));
            items.push((head.device.short, head.digikit.id, text));
        }
        let items: Vec<(&str, u32, &str)> = items
            .iter()
            .map(|(s, id, t)| (s.as_str(), *id, *t))
            .collect();
        let mut stock = StockKeys::from_texts(&items)?;
        for (short, labels) in printed {
            if let Some(d) = stock.devices.get_mut(&short) {
                d.printed = labels;
            }
        }
        Ok(stock)
    }

    /// Every `<device>-keys.toml` of `dir`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load(dir: &std::path::Path) -> Result<StockKeys> {
        let mut files: Vec<(String, String)> = vec![];
        for e in std::fs::read_dir(dir).map_err(|e| err!("{}: {e}", dir.display()))? {
            let path = e.map_err(|e| err!("{}: {e}", dir.display()))?.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.ends_with(".toml") {
                let text =
                    std::fs::read_to_string(&path).map_err(|e| err!("{}: {e}", path.display()))?;
                files.push((name.to_string(), text));
            }
        }
        let files: Vec<(&str, &str)> = files
            .iter()
            .map(|(n, t)| (n.as_str(), t.as_str()))
            .collect();
        StockKeys::from_files(&files)
    }

    /// The files this crate was built with (for a build with no file system, the browser's): the embedded device files.
    pub fn embedded() -> StockKeys {
        StockKeys::from_files(crate::devdata::DEVICE_FILES).expect("the keys files parse")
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

    /// The logical keys of group `name` on `device` as one range: the first key and how many. `Ok(None)` when the device has no such group; an error when a key of the group is no
    /// logical key or the keys are not consecutive (a range is the one shape a binding's press has).
    pub fn group_range(&self, device: &str, name: &str) -> Result<Option<KeyRange>> {
        let Some(d) = self.devices.get(device) else {
            return Ok(None);
        };
        let Some(labels) = d.groups.get(name) else {
            return Ok(None);
        };
        let keys: Option<Vec<u8>> = labels.iter().map(|l| d.key(l)).collect();
        let keys = keys.filter(|k| !k.is_empty()).ok_or_else(|| {
            err!("press group {name} on {device}: a key of the group is no logical key")
        })?;
        if keys.windows(2).any(|w| w[1] != w[0] + 1) {
            return Err(err!(
                "press group {name} on {device}: the keys are not consecutive logical keys"
            ));
        }
        Ok(Some(KeyRange::new(keys[0], keys.len() as u8)))
    }

    /// The logical keys a hold or press entry of a combination names: a label, or `group:<name>`; empty for what no logical key names (`turn:...`, an encoder).
    fn keys_of(&self, device: &DeviceKeys, entry: &str) -> Vec<u8> {
        match entry.strip_prefix("group:") {
            Some(name) => device
                .groups
                .get(name)
                .map(|g| g.iter().filter_map(|l| device.key(l)).collect())
                .unwrap_or_default(),
            None => device.key(entry).into_iter().collect(),
        }
    }

    /// The combinations of `device` that act everywhere, for the table the runtime carries: the ones of a `global` context that take one press and name logical
    /// keys on both sides (a double press is the same keys as its single press; an encoder turn or a push is no logical key). Each needs a `name`.
    ///
    /// No two rows share a pair of keys, so a binding is taken by at most one. A binding has one hold key: a combination that holds several keys at once names a pair only where no
    /// combination of one held key does (FUNC + TRIG mutes tracks; it chooses a bank only with PTN held too). Two that hold as many keys and share a pair are refused.
    pub fn global_chords(&self, device: &str) -> Result<Vec<StockChord>> {
        let Some(d) = self.devices.get(device) else {
            return Ok(vec![]);
        };
        let mut combos: Vec<&Combo> = d
            .combos
            .iter()
            .filter(|c| c.context == "global" && c.count == 1)
            .collect();
        // those of one held key first, each group in the order of the file
        combos.sort_by_key(|c| c.hold.len());
        let mut out: Vec<(StockChord, usize)> = vec![];
        for c in combos {
            let hold = ranges(c.hold.iter().flat_map(|h| self.keys_of(d, h)).collect());
            let press = ranges(self.keys_of(d, &c.press));
            if hold.is_empty() || press.is_empty() {
                continue;
            }
            let name = c
                .name
                .as_deref()
                .filter(|n| !n.is_empty() && n.len() <= NAME_MAX)
                .ok_or_else(|| {
                    err!("{device}: the global combination {:?} needs a `name` of 1 to {NAME_MAX} characters", c.action)
                })?;
            let held = c.hold.len();
            for hold in &hold {
                for press in &press {
                    let taken = out
                        .iter()
                        .find(|(o, _)| o.hold.overlaps(hold) && o.press.overlaps(press));
                    if let Some((other, fewer)) = taken {
                        if *fewer < held && covers(&other.hold, hold) && covers(&other.press, press)
                        {
                            continue;
                        }
                        return Err(err!(
                            "{device}: the global combinations {} and {name} share keys",
                            other.name
                        ));
                    }
                    let chord = StockChord {
                        hold: *hold,
                        press: *press,
                        name: name.to_string(),
                    };
                    out.push((chord, held));
                }
            }
        }
        Ok(out.into_iter().map(|(chord, _)| chord).collect())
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
        StockKeys::from_texts(&[("da", 1, KEYS)]).unwrap()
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
    fn a_label_the_device_prints_names_its_logical_key() {
        let device = "[device]\nshort = \"da\"\n[digikit]\nid = 1\n[input.key_labels]\nSRC = \"SYN\"\n";
        let keys = "[[combo]]\nhold = [\"FUNC\"]\npress = \"SYN\"\naction = \"machine\"\ncontext = \"global\"\n";
        let s = StockKeys::from_files(&[("a-keys.toml", keys), ("a.toml", device)]).unwrap();
        assert_eq!(s.clashes("da", &binding("FUNC", "SRC", 1)).len(), 1);
        // without the label, SYN names no key
        assert!(StockKeys::from_texts(&[("da", 1, keys)])
            .unwrap()
            .clashes("da", &binding("FUNC", "SRC", 1))
            .is_empty());
    }

    #[test]
    fn a_group_is_the_range_of_its_consecutive_logical_keys() {
        let s = stock();
        let first = logical_key("TRIG1").unwrap();
        assert_eq!(
            s.group_range("da", "track").unwrap(),
            Some(KeyRange::new(first, 3))
        );
        assert_eq!(s.group_range("da", "other").unwrap(), None, "no such group");
        assert_eq!(s.group_range("elsewhere", "track").unwrap(), None);
        // TRIG 1 and TRIG 3 skip TRIG 2, and an encoder is no logical key: a range cannot name either
        let gap = StockKeys::from_texts(&[(
            "gap",
            1,
            "[[group]]\nname = \"g\"\nkeys = [\"TRIG 1\", \"TRIG 3\"]\n[[group]]\nname = \"e\"\nkeys = [\"ENCODER A push\"]\n",
        )])
        .unwrap();
        let e = gap.group_range("gap", "g").unwrap_err();
        assert!(e.0.contains("not consecutive"), "{}", e.0);
        let e = gap.group_range("gap", "e").unwrap_err();
        assert!(e.0.contains("no logical key"), "{}", e.0);
    }

    #[test]
    fn a_global_stock_combination_is_a_hard_clash_and_a_page_one_a_soft_clash() {
        // NO held, a track key pressed: the global NO + TRIG 2 and, as NO is in the second combination's hold, nothing else (its press is YES)
        let clashes = stock().clashes("da", &binding("NO", "TRIG1", 3));
        assert_eq!(clashes.len(), 1);
        assert_eq!(clashes[0].severity, Severity::Hard);
        assert_eq!(clashes[0].stock_action, "does a thing");
        // NO held, YES pressed: only the page combination, soft
        let clashes = stock().clashes("da", &binding("NO", "YES", 1));
        assert_eq!(clashes.len(), 1);
        assert_eq!(clashes[0].severity, Severity::Soft);
        assert_eq!(clashes[0].context, "page:FX");
    }

    #[test]
    fn a_binding_that_holds_another_key_or_presses_outside_a_stock_press_has_no_clash() {
        let s = stock();
        assert!(s.clashes("da", &binding("TRK", "TRIG1", 3)).is_empty());
        assert!(s.clashes("da", &binding("NO", "PLAY", 1)).is_empty());
        assert!(
            s.clashes("da", &binding("NO", "TRIG3", 1)).is_empty(),
            "TRIG 3 is not the pressed key of NO's combination (TRIG 2)"
        );
        assert!(s.clashes("other", &binding("NO", "TRIG1", 3)).is_empty());
    }

    #[test]
    fn a_hold_in_a_group_of_a_stock_hold_list_clashes_with_its_press() {
        // hold TRIG 1 (a member of the group the stock combination holds), press YES
        let clashes = stock().clashes("da", &binding("TRIG1", "YES", 1));
        assert_eq!(clashes.len(), 1);
        assert_eq!(clashes[0].stock_action, "page thing");
    }

    #[test]
    fn the_global_chords_are_the_single_press_combinations_of_logical_keys_each_with_a_name() {
        let file = |name: &str| {
            format!(
                "[[group]]\nname = \"g\"\nkeys = [\"TRIG 1\", \"TRIG 2\", \"TRIG 3\"]\n\
                 [[combo]]\nhold = [\"NO\", \"group:g\"]\npress = \"YES\"\naction = \"a\"\ncontext = \"global\"\n{name}\
                 [[combo]]\nhold = [\"NO\"]\npress = \"PLAY\"\ncount = 2\naction = \"double\"\ncontext = \"global\"\n\
                 [[combo]]\nhold = [\"NO\"]\npress = \"STOP\"\naction = \"in a view\"\ncontext = \"page:FX\"\n\
                 [[combo]]\nhold = [\"NO\"]\npress = \"turn:ENCODER A\"\naction = \"turn\"\ncontext = \"global\"\n"
            )
        };
        let chords = |text: &str| {
            StockKeys::from_texts(&[("da", 1, text)])
                .unwrap()
                .global_chords("da")
        };
        let key = |label: &str| logical_key(label).unwrap();
        let yes = KeyRange::single(key("YES"));
        let got: Vec<(KeyRange, KeyRange)> = chords(&file("name = \"DOES A\"\n"))
            .unwrap()
            .iter()
            .map(|c| (c.hold, c.press))
            .collect();
        // NO alone and the three track keys as one range
        assert_eq!(
            got,
            [
                (KeyRange::single(key("NO")), yes),
                (KeyRange::new(key("TRIG1"), 3), yes)
            ]
        );
        let e = chords(&file("")).unwrap_err();
        assert!(e.0.contains("needs a `name`"), "{}", e.0);
    }

    #[test]
    fn a_combination_of_more_held_keys_does_not_name_a_pair_again_and_two_of_as_many_are_refused() {
        let combo = |hold: &str, press: &str, name: &str| {
            format!("[[combo]]\nhold = [{hold}]\npress = \"{press}\"\naction = \"a\"\ncontext = \"global\"\nname = \"{name}\"\n")
        };
        let chords = |text: &str| {
            StockKeys::from_texts(&[("da", 1, text)])
                .unwrap()
                .global_chords("da")
        };
        let three = combo("\"FUNC\", \"PTN\"", "YES", "THREE KEYS");
        let got = chords(&(three + &combo("\"FUNC\"", "YES", "TWO KEYS"))).unwrap();
        let names: Vec<(u8, &str)> = got.iter().map(|c| (c.hold.first(), c.name.as_str())).collect();
        assert_eq!(
            names,
            [
                (logical_key("FUNC").unwrap(), "TWO KEYS"),
                (logical_key("PTN").unwrap(), "THREE KEYS")
            ]
        );
        let both = combo("\"FUNC\"", "YES", "ONE") + &combo("\"FUNC\"", "YES", "OTHER");
        assert!(chords(&both).unwrap_err().0.contains("share keys"));
    }
}
