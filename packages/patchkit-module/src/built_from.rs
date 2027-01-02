//! `BuiltFrom`: the hash of the inputs of a device's flashed part, the release's standard `device` patch set: the content of its objects
//! without the core's identity record, what its manifests say about placing and patching them, and the anchors of the port files that they
//! name. A core and a package that hold the same value were built from the same source, so they fit. It needs no stock firmware: CI compares
//! it with the record, and patchkit writes it into the identity record of the core it makes.

use crate::module::{Library, Module};
use crate::resident::closure;
use patchkit_firmware::devdata::DeviceInfo;
use patchkit_firmware::error::*;
use patchkit_firmware::port::{Anchor, Port, Registry};
use patchkit_object::object_digest::{IDENTITY, digest};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

pub type BuiltFrom = [u8; 8];

/// The value as the lists and messages write it.
pub fn text(built: BuiltFrom) -> String {
    built.iter().map(|b| format!("{b:02x}")).collect()
}

/// The value of the device `info` for the sources in `lib` and the ports in `reg`.
pub fn of(lib: &Library, reg: &Registry, info: &DeviceInfo) -> Result<BuiltFrom> {
    let dev = info.short.as_str();
    let mut ids = closure(lib, info, info.patch_set("device")?)?;
    if !ids.iter().any(|id| id == "core/runtime") {
        return Err(err!("{dev}: the `device` patch set holds no core/runtime"));
    }
    ids.sort();
    let mut hash = Sha256::new();
    let mut names = BTreeSet::new();
    let mut identity = false;
    for id in &ids {
        let m = lib.get(id).ok_or_else(|| err!("no module {id}"))?;
        let shape = format!("{id}\n{}", m.manifest.flashed_shape());
        names.extend(tokens(&shape));
        hash.update(shape);
        let mut objects = vec![];
        for (o, r) in m.objects.iter().zip(&m.manifest.object) {
            if !r.devices.is_empty() && !r.devices.iter().any(|d| d == dev) {
                continue;
            }
            names.extend(externs(m, o, dev));
            identity |= o.symbols.iter().any(|s| s.name == IDENTITY && s.size > 0);
            objects.push(digest(o, &|_| None));
        }
        objects.sort();
        hash.update(objects.concat());
        // what a manifest reads from files beside it
        hash.update(format!("{:?}{:?}", m.alloc, m.payloads));
    }
    // without the record a release would change the hash: a renamed or folded record must not pass unseen
    if !identity {
        return Err(err!("{dev}: no flashed object holds {IDENTITY}"));
    }
    hash.update(anchors(reg, dev, &names)?);
    Ok(hash.finalize()[..8]
        .try_into()
        .expect("a sha256 has eight bytes"))
}

/// The names outside the object `o` as the port files may hold them.
fn externs(m: &Module, o: &patchkit_object::dko::Dko, dev: &str) -> Vec<String> {
    let refs = m.manifest.object.iter();
    let renames = refs
        .filter(|r| r.devices.is_empty() || r.devices.iter().any(|d| d == dev))
        .flat_map(|r| &r.externs);
    let renamed: std::collections::BTreeMap<&String, &String> = renames.collect();
    o.symbols
        .iter()
        .filter(|s| s.section.is_none())
        // an extern may carry the anchor's name under another symbol (`[object.externs]`)
        .flat_map(|s| tokens(renamed.get(&s.name).copied().unwrap_or(&s.name)))
        .collect()
}

/// The firmware names a text can hold: every dotted word of it (`image.u32(x) - cf.data.y`); a hook's `tail` and `return` name the hook.
fn tokens(text: &str) -> Vec<String> {
    let word = |c: char| c.is_ascii_alphanumeric() || "_.*".contains(c);
    text.split(|c: char| !word(c))
        .filter(|w| w.contains('.'))
        .flat_map(|w| {
            let site = w.strip_prefix("hook.").and_then(|r| {
                r.strip_suffix(".tail")
                    .or_else(|| r.strip_suffix(".return"))
            });
            [Some(w), site].into_iter().flatten().map(str::to_string)
        })
        .collect()
}

/// Whether the anchor `name` is one the pattern names (`*` stands for any run of characters).
fn matches(pattern: &str, name: &str) -> bool {
    let mut parts = pattern.split('*');
    let Some(mut rest) = parts.next().and_then(|first| name.strip_prefix(first)) else {
        return false;
    };
    let mut parts = parts.peekable();
    if parts.peek().is_none() {
        return rest.is_empty();
    }
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            return rest.ends_with(part);
        }
        let Some(at) = rest.find(part) else {
            return false;
        };
        rest = &rest[at + part.len()..];
    }
    true
}

/// Every anchor, hook and region of the device's port files that `names` names (patterns expanded), one line each, and each port's limits.
fn anchors(reg: &Registry, dev: &str, names: &BTreeSet<String>) -> Result<String> {
    let mut ports: Vec<&Port> = reg.ports.iter().filter(|p| p.port.device == dev).collect();
    ports.sort_by_key(|p| p.id());
    let mut out = String::new();
    for p in ports {
        out.push_str(&format!(
            "{} {}\n",
            p.id(),
            serde_json::to_string(&p.limits)?
        ));
        for name in names {
            let found: Vec<&Anchor> = if name.contains('*') {
                p.anchor.iter().filter(|a| matches(name, &a.name)).collect()
            } else {
                p.anchor(name).into_iter().collect()
            };
            for a in found {
                out.push_str(&format!("{} {}\n", p.id(), serde_json::to_string(a)?));
            }
            if let Some(h) = p.hook(name) {
                out.push_str(&format!("{} {}\n", p.id(), serde_json::to_string(h)?));
                if let Some(a) = p.anchor(&h.name) {
                    out.push_str(&format!("{} {}\n", p.id(), serde_json::to_string(a)?));
                }
            }
            if let Some(r) = p.region(name) {
                out.push_str(&format!("{} {}\n", p.id(), serde_json::to_string(r)?));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
