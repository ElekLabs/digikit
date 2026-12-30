//! The hash of one device's flashed part: the content of its objects without the core's identity record ([`object_digest`](super::object_digest)), what the module manifests say
//! about placing and patching them, and the firmware addresses those names resolve to in the port files. No path and no time goes in.

use super::object_digest::{IDENTITY, digest};
use crate::flashed;
use patchkit::devdata::DeviceInfo;
use patchkit::error::*;
use patchkit::module::Library;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::Path;
use toml::Value;

/// The tables of a manifest that do not shape the flashed bytes: what the module is, the generators (their output is in the objects), the
/// system package's object (on the card) and the firmware list.
const NOT_FLASHED: [&str; 4] = ["module", "gen", "system_package", "targets"];

/// `value` with its keys sorted, every name in it added to `names`.
fn canonical(value: &Value, out: &mut String, names: &mut BTreeSet<String>) {
    match value {
        Value::Table(t) => {
            let mut keys: Vec<&String> = t.keys().collect();
            keys.sort();
            out.push('{');
            for k in keys {
                out.push_str(&format!("{k:?}:"));
                canonical(&t[k.as_str()], out, names);
                out.push(',');
            }
            out.push('}');
        }
        Value::Array(a) => {
            out.push('[');
            for v in a {
                canonical(v, out, names);
                out.push(',');
            }
            out.push(']');
        }
        Value::String(s) => {
            names.insert(s.clone());
            out.push_str(&format!("{s:?}"));
        }
        other => out.push_str(&other.to_string()),
    }
}

/// The hash of the flashed part of `info`.
pub(super) fn of(
    root: &Path,
    lib: &Library,
    info: &DeviceInfo,
    roots: &[String],
) -> Result<String> {
    let dev = info.short.as_str();
    let mut hash = Sha256::new();
    let mut names = BTreeSet::new();
    let mut identity = false;
    let mut ids = flashed::ids(lib, info, roots)?;
    ids.sort();
    for id in &ids {
        let m = lib.get(id).ok_or_else(|| err!("no module {id}"))?;
        let path = m.dir.join("module.toml");
        let text = std::fs::read_to_string(&path).map_err(|e| err!("{}: {e}", path.display()))?;
        let mut manifest: toml::Table = toml::from_str(&text).map_err(|e| err!("{id}: {e}"))?;
        for key in NOT_FLASHED {
            manifest.remove(key);
        }
        let mut canon = format!("{id}\n");
        canonical(&Value::Table(manifest), &mut canon, &mut names);
        hash.update(canon);
        let mut objects = vec![];
        for (o, r) in m.objects.iter().zip(&m.manifest.object) {
            if !r.devices.is_empty() && !r.devices.iter().any(|d| d == dev) {
                continue;
            }
            names.extend(
                o.symbols
                    .iter()
                    .filter(|s| s.section.is_none())
                    .map(|s| s.name.clone()),
            );
            identity |= o.symbols.iter().any(|s| s.name == IDENTITY && s.size > 0);
            objects.push(digest(o));
        }
        objects.sort();
        hash.update(objects.concat());
    }
    // without the record a release would change the hash: a renamed or folded record must not pass unseen
    if !identity {
        return Err(err!("{dev}: no flashed object holds {IDENTITY}"));
    }
    hash.update(anchors(root, dev, &names)?);
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Every anchor, hook and region of the device's port files that `names` names, one line each.
fn anchors(root: &Path, dev: &str, names: &BTreeSet<String>) -> Result<String> {
    let mut ports = patchkit::port::Registry::from_dir(&root.join("ports"))?.ports;
    ports.sort_by_key(|p| p.id());
    let mut out = String::new();
    for p in ports.iter().filter(|p| p.port.device == dev) {
        for name in names {
            if let Some(a) = p.anchor(name) {
                out.push_str(&format!("{} {}\n", p.id(), serde_json::to_string(a)?));
            }
            if let Some(h) = p.hook(name) {
                out.push_str(&format!("{} {}\n", p.id(), serde_json::to_string(h)?));
            }
            if let Some(r) = p.region(name) {
                out.push_str(&format!("{} {}\n", p.id(), serde_json::to_string(r)?));
            }
        }
    }
    Ok(out)
}
