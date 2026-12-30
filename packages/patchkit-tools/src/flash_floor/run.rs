//! The command: `flash-floor check` and `flash-floor declare needed | silent REASON`.

use super::image_hash;
use super::change::{Built, Declaration, declare, mismatch};
use super::part_hash;
use crate::flashed;
use patchkit::apply;
use patchkit::error::*;
use patchkit::port::Registry;
use std::collections::BTreeMap;
use patchkit_contract::flash_floor::{FILE, core_revision, read, rewrite};
use std::path::Path;

const USAGE: &str = "usage: flash-floor check | declare needed | declare silent REASON";

/// The stock firmwares in `firmware/`, each with its file's bytes, by the port it is for.
fn stock_images(root: &Path, reg: &Registry) -> Result<Vec<(String, String, Vec<u8>)>> {
    let dir = root.join("firmware");
    let mut files: Vec<_> = match std::fs::read_dir(&dir) {
        Ok(entries) => entries.filter_map(|e| Some(e.ok()?.path())).collect(),
        Err(_) => return Ok(vec![]),
    };
    files.sort();
    let mut out = vec![];
    for path in files.iter().filter(|p| p.extension().is_some_and(|x| x == "syx")) {
        let bytes = std::fs::read(path).map_err(|e| err!("{}: {e}", path.display()))?;
        let sha = patchkit::firmware::Firmware::parse(&bytes)?.syx_sha256;
        if let Some(port) = reg.find(&sha) {
            out.push((port.port.device.clone(), port.id(), bytes));
        }
    }
    Ok(out)
}

/// Every device with what its flashed part is now.
fn built(root: &Path) -> Result<Vec<(String, Built)>> {
    let sets = flashed::roots()?;
    // the first load builds no content module; it says which modules to read
    let first = flashed::load(root, &[])?;
    let mut ids = vec![];
    for (info, roots) in &sets {
        ids.extend(flashed::ids(&first, info, roots)?);
    }
    ids.sort();
    ids.dedup();
    let mut lib = flashed::load(root, &ids)?;
    lib.lower(&patchkit::typed::Models::from_dir(&root.join("devices"))?)?;
    let reg = Registry::from_dir(&root.join("ports"))?;
    let stocks = stock_images(root, &reg)?;
    sets.into_iter()
        .map(|(info, roots)| {
            let order = flashed::ids(&lib, info, roots)?;
            let mut images = BTreeMap::new();
            for (_, port, stock) in stocks.iter().filter(|(dev, ..)| *dev == info.short) {
                // a firmware that the set is not built for is a fact too: it is recorded and compared like a hash
                let built_for = order.iter().all(|id| {
                    reg.by_id(port)
                        .zip(lib.get(id))
                        .is_some_and(|(p, m)| apply::compatible(m, p).is_ok())
                });
                let hash = if built_for {
                    image_hash::of(stock, &reg, &lib, &order)
                        .map_err(|e| err!("{port}: the flashed image: {e}"))?
                } else {
                    "not built for this firmware".to_string()
                };
                images.insert(port.clone(), hash);
            }
            let built = Built {
                hash: part_hash::of(root, &lib, info, roots)?,
                images,
            };
            Ok((info.short.clone(), built))
        })
        .collect()
}

pub fn run(root: &Path, args: &[String]) -> Result<()> {
    let declaration = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["check"] => None,
        ["declare", "needed"] => Some(Declaration::Needed),
        ["declare", "silent", reason] => Some(Declaration::Silent(reason.to_string())),
        _ => return Err(err!("{USAGE}")),
    };
    let decl = dkdecl::Decl::read(root).map_err(|e| err!("sdk/decl: {e}"))?;
    let mut records = read(&decl).map_err(|e| err!("{e}"))?;
    let all = built(root)?;
    let unchecked: Vec<&str> = all
        .iter()
        .filter(|(_, b)| b.images.is_empty())
        .map(|(dev, _)| dev.as_str())
        .collect();
    if !unchecked.is_empty() {
        println!(
            "flash-floor: {}: no stock firmware in firmware/: only the inputs are compared, not the image",
            unchecked.join(", ")
        );
    }
    let changed: Vec<(String, Built, &str)> = all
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
            .map(|(dev, _, why)| format!("  {dev}: {why}"))
            .collect();
        return Err(err!(
            "flash-floor:\n{}\nSay what this change means for an older core (docs/DEVELOPMENT.md \"When the flashed part changes\"):\n  \
             patchkit-tools --root . flash-floor declare needed\n  patchkit-tools --root . flash-floor declare silent \"REASON\"",
            list.join("\n")
        ));
    };
    let next = core_revision(&records) + 1;
    for (dev, b, _) in &changed {
        let record = declare(records.get(dev), b, next, &declaration)
            .map_err(|e| err!("{dev}: {e}"))?;
        println!("{dev}: revision {}", record.revision);
        records.insert(dev.clone(), record);
    }
    let path = root.join(dkdecl::DIR).join(FILE);
    let text = std::fs::read_to_string(&path).map_err(|e| err!("{}: {e}", path.display()))?;
    std::fs::write(&path, rewrite(&text, &records)).map_err(|e| err!("{}: {e}", path.display()))?;
    println!("flash-floor: {} record(s) written", changed.len());
    if core_revision(&records) >= next {
        println!("flash-floor: run `mise run gen:modules`, so that the next core reports revision {next}");
    }
    Ok(())
}
