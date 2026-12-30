//! The command: `flash-floor check` and `flash-floor declare needed | offered TEXT | silent REASON`.

use super::change::{Built, Declaration, declare, mismatch};
use super::part_hash;
use crate::flashed;
use patchkit::error::*;
use patchkit_contract::flash_floor::{FILE, read, rewrite};
use std::path::Path;

const USAGE: &str = "usage: flash-floor check | declare needed | declare offered TEXT | declare silent REASON";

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
    let lib = flashed::load(root, &ids)?;
    let version = patchkit::dkm::runtime_version();
    let table = format!(
        "{}.{}",
        dkrt_abi::resident::RESIDENT_MAJOR,
        dkrt_abi::resident::RESIDENT_MINOR
    );
    sets.into_iter()
        .map(|(info, roots)| {
            let built = Built {
                version: patchkit::dkm::fmt_runtime(version),
                table: table.clone(),
                hash: part_hash::of(root, &lib, info, roots)?,
            };
            Ok((info.short.clone(), built))
        })
        .collect()
}

pub fn run(root: &Path, args: &[String]) -> Result<()> {
    let declaration = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["check"] => None,
        ["declare", "needed"] => Some(Declaration::Needed),
        ["declare", "offered", text] => Some(Declaration::Offered(text.to_string())),
        ["declare", "silent", reason] => Some(Declaration::Silent(reason.to_string())),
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
             patchkit-tools --root . flash-floor declare needed\n  patchkit-tools --root . flash-floor declare offered \"TEXT for users\"\n  \
             patchkit-tools --root . flash-floor declare silent \"REASON for developers\"",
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
