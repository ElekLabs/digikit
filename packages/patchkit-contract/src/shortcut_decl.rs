//! `ShortcutDecls`: the `[[shortcut]]` entries of a module's `module.toml` (docs/plans/shortcuts.md section 3). A module owns an action (id, label, callbacks); the shortcuts
//! service owns the binding. The declaration gives the action's default keys; this owner parses and checks it, resolves its key group on each device the module targets, and
//! writes one constant per action into the module's `build/gen/module_ids.h` (`DK_SHORTCUT_<ACTION>`, a `dk_shortcut_def` that `dk_shortcuts_bind` takes).
//!
//! ```toml
//! [[shortcut]]
//! action = "solo"
//! label = "Solo track"
//! default = { hold = "NO", press = "group:track" }
//! ```

use crate::error::*;
use crate::stock_keys::{Severity, StockKeys, key_name, logical_key};
use dkrt_sdk::key_pair::KeyPair;
use dkrt_sdk::key_range::KeyRange;
use serde::Deserialize;

/// `<ID>` of a constant name: the id upper-cased, `-` as `_`.
pub fn const_suffix(id: &str) -> String {
    id.to_ascii_uppercase().replace('-', "_")
}

/// The default keys of an action: the key to hold and the key, or `group:<name>` of the device's keys file, to press.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ShortcutKeys {
    pub hold: String,
    pub press: String,
}

/// An entry of `[[shortcut]]`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ShortcutDecl {
    pub action: String,
    pub label: String,
    pub default: ShortcutKeys,
}

/// Bindings of one module (`MAX_PER_MODULE` of the shortcuts service).
const MAX_PER_MODULE: usize = 4;
/// Characters of a label (the record field is 24 bytes with the NUL).
const LABEL_MAX: usize = 23;

/// The most devices one constant carries entries for (`DK_SHORTCUT_DEVICES` of <dk/platform/shortcuts.h>).
const MAX_DEVICES: usize = 4;

/// The keys of an action on one target device: the runtime's id of the device and the hold key with the press range (`KeyPair` of `dkrt-sdk`, the one range and clash rule).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceKeys {
    device: String,
    id: u32,
    keys: KeyPair,
}

impl DeviceKeys {
    pub fn device(&self) -> &str {
        &self.device
    }

    pub fn id(&self) -> u32 {
        self.id
    }

    pub fn keys(&self) -> KeyPair {
        self.keys
    }
}

/// A declaration with its keys resolved on every target device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    action: String,
    label: String,
    targets: Vec<DeviceKeys>,
}

impl Resolved {
    pub fn action(&self) -> &str {
        &self.action
    }

    /// The keys on each target device, in the order of the module's ports.
    pub fn targets(&self) -> &[DeviceKeys] {
        &self.targets
    }

    /// The hash of the action id, the first word of the generated constant and of the shortcut record.
    pub fn action_hash(&self) -> u32 {
        dkheader::name_hash(&self.action)
    }
}

/// The declarations of one module.
pub struct ShortcutDecls<'a> {
    module: &'a str,
    decls: &'a [ShortcutDecl],
}

impl<'a> ShortcutDecls<'a> {
    /// The declarations of `module` and what needs no device: at most 4, a unique action id of lower-case letters, digits, `-` and `_`, a label of 1 to 23 printable characters
    /// without `"` and `\`, a hold key that is a key and not a group, a press that is a key or `group:<name>`.
    pub fn parse(module: &'a str, decls: &'a [ShortcutDecl]) -> Result<ShortcutDecls<'a>> {
        let who = |d: &ShortcutDecl| format!("{module}: [[shortcut]] {:?}", d.action);
        if decls.len() > MAX_PER_MODULE {
            return Err(err!(
                "{module}: {} [[shortcut]] entries: a module has {MAX_PER_MODULE} at most",
                decls.len()
            ));
        }
        for (i, d) in decls.iter().enumerate() {
            let id_ok = !d.action.is_empty()
                && d.action.bytes().all(|c| {
                    c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-' || c == b'_'
                });
            if !id_ok {
                return Err(err!(
                    "{}: action: use lower-case ascii letters, digits, `-` and `_`",
                    who(d)
                ));
            }
            if decls[..i].iter().any(|e| e.action == d.action) {
                return Err(err!("{}: declared twice", who(d)));
            }
            let label_ok = (1..=LABEL_MAX).contains(&d.label.len())
                && d.label
                    .bytes()
                    .all(|c| (0x20..=0x7e).contains(&c) && c != b'"' && c != b'\\');
            if !label_ok {
                return Err(err!(
                    "{}: label: 1 to {LABEL_MAX} characters from space to tilde, without `\"` and `\\`",
                    who(d)
                ));
            }
            if logical_key(&d.default.hold).is_none() {
                return Err(err!(
                    "{}: hold {:?} is not a key of [keys] order in sdk/sdk.toml",
                    who(d),
                    d.default.hold
                ));
            }
            let press = &d.default.press;
            if press.strip_prefix("group:").is_none() && logical_key(press).is_none() {
                return Err(err!(
                    "{}: press {press:?} is not a key (nor `group:<name>`)",
                    who(d)
                ));
            }
        }
        Ok(ShortcutDecls { module, decls })
    }

    pub fn is_empty(&self) -> bool {
        self.decls.is_empty()
    }

    /// The declarations with their keys resolved on each device in `devices` (short names). A group must exist on each device and name consecutive logical
    /// keys; the range may differ between devices (the constant carries one entry for each). On each device the hold key must not be in the press range, and two actions
    /// of the module must not take overlapping keys under one hold key.
    pub fn resolve(&self, stock: &StockKeys, devices: &[String]) -> Result<Vec<Resolved>> {
        if let (true, Some(d)) = (devices.is_empty(), self.decls.first()) {
            return Err(err!(
                "{}: [[shortcut]] {:?}: the module targets no device",
                self.module,
                d.action
            ));
        }
        if devices.len() > MAX_DEVICES {
            return Err(err!(
                "{}: the module targets {} devices: a shortcut constant has entries for {MAX_DEVICES} at most",
                self.module,
                devices.len()
            ));
        }
        let mut out: Vec<Resolved> = vec![];
        for d in self.decls {
            let who = format!("{}: [[shortcut]] {:?}", self.module, d.action);
            let hold = logical_key(&d.default.hold).expect("parse checked the hold key");
            let mut targets = vec![];
            for device in devices {
                let id = stock
                    .runtime_id(device)
                    .ok_or_else(|| err!("{who}: no devices/*-keys.toml for {device}"))?;
                let (first, count) = match d.default.press.strip_prefix("group:") {
                    None => (
                        logical_key(&d.default.press).expect("parse checked the key"),
                        1,
                    ),
                    Some(name) => {
                        let labels = stock.group(device, name).ok_or_else(|| {
                            err!(
                                "{who}: press group:{name}: {device}'s keys file has no such group"
                            )
                        })?;
                        let keys: Option<Vec<u8>> = labels.iter().map(|l| logical_key(l)).collect();
                        let keys = keys.filter(|k| !k.is_empty()).ok_or_else(|| {
                            err!("{who}: press group:{name} on {device}: a key of the group is no logical key")
                        })?;
                        if keys.windows(2).any(|w| w[1] != w[0] + 1) {
                            return Err(err!(
                                "{who}: press group:{name} on {device}: the keys are not consecutive logical keys"
                            ));
                        }
                        (keys[0], keys.len() as u8)
                    }
                };
                let keys = KeyPair::new(hold, KeyRange::new(first, count));
                if keys.press().contains(u32::from(hold)).is_some() {
                    return Err(err!(
                        "{who}: on {device} the hold key {} is inside the press range",
                        d.default.hold
                    ));
                }
                if let Some(other) = out.iter().find(|o| {
                    o.targets
                        .iter()
                        .any(|t| t.device == *device && t.keys.clashes(&keys))
                }) {
                    return Err(err!(
                        "{who}: on {device} takes keys of {:?} under the same hold key",
                        other.action
                    ));
                }
                targets.push(DeviceKeys {
                    device: device.clone(),
                    id,
                    keys,
                });
            }
            out.push(Resolved {
                action: d.action.clone(),
                label: d.label.clone(),
                targets,
            });
        }
        Ok(out)
    }

    /// One warning for each stock combination that a declared default takes, on each of `devices` (for the pack step: a warning, never an error). A global combination is a
    /// hard clash (the firmware acts on it in every view), a page or mode one a soft clash.
    pub fn stock_warnings(&self, stock: &StockKeys, devices: &[String]) -> Result<Vec<String>> {
        let mut out = vec![];
        for r in self.resolve(stock, devices)? {
            let decl = self.decls.iter().find(|d| d.action == r.action);
            let keys = decl.map_or(String::new(), |d| {
                format!("hold {}, press {}", d.default.hold, d.default.press)
            });
            for t in r.targets() {
                for c in stock.clashes(t.device(), &t.keys()) {
                    let how = match c.severity {
                        Severity::Hard => "takes a global stock combination",
                        Severity::Soft => "takes a stock combination of a view",
                    };
                    out.push(format!(
                        "{}: shortcut {:?} ({keys}) {how} on {}: {:?} ({})",
                        self.module, r.action, c.device, c.stock_action, c.context
                    ));
                }
            }
        }
        Ok(out)
    }

    /// The text that goes after the `#pragma once` of `build/gen/module_ids.h`: one constant per action, `DK_SHORTCUT_<ACTION>`, a `dk_shortcut_def` with one
    /// `{device id, hold, first press key, count}` entry per target device (the shortcuts service picks the entry of the device it runs on).
    pub fn header(resolved: &[Resolved]) -> String {
        let name = |k: u8| key_name(k).expect("a resolved key has a name");
        let mut t = String::from("#include <dk/platform/shortcuts.h>\n");
        for r in resolved {
            let entries: Vec<String> = r
                .targets()
                .iter()
                .map(|d| {
                    format!(
                        "{{{}u, DK_KEY_{}, DK_KEY_{}, {}u}}",
                        d.id(),
                        name(d.keys().hold()),
                        name(d.keys().press().first()),
                        d.keys().press().count()
                    )
                })
                .collect();
            t += &format!(
                "static const dk_shortcut_def DK_SHORTCUT_{} = {{0x{:08x}u, \"{}\", {{{}}}}};\n",
                const_suffix(&r.action),
                r.action_hash(),
                r.label,
                entries.join(", ")
            );
        }
        t
    }
}

/// The short names of the devices a module's ports are for (`<short>-<version>` is `<short>`), in order, once each.
pub fn target_devices(ports: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for p in ports {
        let short = p.split('-').next().unwrap_or(p).to_string();
        if !out.contains(&short) {
            out.push(short);
        }
    }
    out
}

#[cfg(test)]
mod tests;
