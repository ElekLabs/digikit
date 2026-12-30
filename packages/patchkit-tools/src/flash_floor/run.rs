//! The command: `flash-floor check` and `flash-floor declare --required | --optional REASON`.

use super::change::{Built, Declaration, declare, mismatch};
use super::object_digest::VersionWords;
use super::part_hash;
use crate::flashed;
use patchkit::error::*;
use patchkit::module::Library;
use patchkit_contract::flash_floor::{FILE, read, rewrite};
use std::path::Path;

const USAGE: &str = "usage: flash-floor check | declare --required | declare --optional REASON";

/// The service ABI of the target build: header word `H_SVC_ABI` of a packed service file (the host's own value differs: it has 64-bit
/// pointers). None for a device with no Rust service.
fn svc_abi(root: &Path, lib: &Library, device: &str) -> Result<Option<u32>> {
    let ports = patchkit::port::Registry::from_dir(&root.join("ports"))?;
    let options = patchkit::pack::PackOptions {
        device: Some(device.to_string()),
        ports: Some(Ok(ports)),
        ..Default::default()
    };
    let services = lib
        .modules
        .iter()
        .filter(|m| m.manifest.module.service.is_some() && m.manifest.module.category != "test");
    for m in services {
        if !flashed::pack_devices(m).iter().any(|d| d == device) {
            continue;
        }
        let bytes = patchkit::pack::pack_module(lib, m.id(), &options)?.bytes;
        let at = dkheader::H_SVC_ABI as usize;
        let abi = u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        if abi != 0 {
            return Ok(Some(abi));
        }
    }
    Ok(None)
}

/// Every device with what its flashed part is now.
fn built(root: &Path) -> Result<Vec<(String, Built)>> {
    let sets = flashed::roots()?;
    // the first load builds no content module; it says which modules to read
    let first = flashed::load(root, &[])?;
    let mut ids: Vec<String> = first
        .modules
        .iter()
        .filter(|m| m.manifest.module.service.is_some() && m.manifest.module.category != "test")
        .map(|m| m.id().to_string())
        .collect();
    for (info, roots) in &sets {
        ids.extend(flashed::ids(&first, info, roots)?);
    }
    ids.sort();
    ids.dedup();
    let lib = flashed::load(root, &ids)?;
    let version = patchkit::dkm::runtime_version();
    let table = format!(
        "{}.{}",
        dkrt_abi::resident::RESIDENT_MAJOR,
        dkrt_abi::resident::RESIDENT_MINOR
    );
    sets.into_iter()
        .map(|(info, roots)| {
            let words = VersionWords::new(version, svc_abi(root, &lib, &info.short)?);
            let built = Built {
                version: patchkit::dkm::fmt_runtime(version),
                table: table.clone(),
                hash: part_hash::of(root, &lib, info, roots, &words)?,
            };
            Ok((info.short.clone(), built))
        })
        .collect()
}

pub fn run(root: &Path, args: &[String]) -> Result<()> {
    let declaration = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["check"] => None,
        ["declare", "--required"] => Some(Declaration::Required),
        ["declare", "--optional", reason] => Some(Declaration::Optional(reason.to_string())),
        _ => return Err(err!("{USAGE}")),
    };
    let decl = dkdecl::Decl::read(root).map_err(|e| err!("sdk/decl: {e}"))?;
    let mut records = read(&decl).map_err(|e| err!("{e}"))?;
    let changed: Vec<(String, Built, &str)> = built(root)?
        .into_iter()
        .filter_map(|(dev, b)| {
            let why = mismatch(records.get(&dev), &b)?;
            Some((dev, b, why))
        })
        .collect();
    let Some(declaration) = declaration else {
        if changed.is_empty() {
            println!("flash-floor: the flashed part matches its record");
            return Ok(());
        }
        let list: Vec<String> = changed
            .iter()
            .map(|(dev, b, why)| format!("  {dev}: {why} (hash {})", b.hash))
            .collect();
        return Err(err!(
            "flash-floor:\n{}\nSay if an update needs a flash for this change (docs/DEVELOPMENT.md \"When the flashed part changes\"):\n  \
             patchkit-tools --root . flash-floor declare --required\n  patchkit-tools --root . flash-floor declare --optional \"REASON\"",
            list.join("\n")
        ));
    };
    for (dev, b, _) in &changed {
        let record = declare(records.get(dev), b, &declaration).map_err(|e| err!("{dev}: {e}"))?;
        println!("{dev}: floor {}, offered {}", record.floor, record.offered);
        records.insert(dev.clone(), record);
    }
    let path = root.join(dkdecl::DIR).join(FILE);
    let text = std::fs::read_to_string(&path).map_err(|e| err!("{}: {e}", path.display()))?;
    std::fs::write(&path, rewrite(&text, &records)).map_err(|e| err!("{}: {e}", path.display()))?;
    println!("flash-floor: {} record(s) written", changed.len());
    Ok(())
}
