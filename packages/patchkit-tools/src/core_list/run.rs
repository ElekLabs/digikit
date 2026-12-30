//! The command: `core-list check` and `core-list declare needs-this-core | still-runs REASON`.

use super::change::{Built, Declaration, declare, mismatch};
use super::part_hash;
use crate::flashed;
use patchkit::apply;
use patchkit::core_name;
use patchkit::error::*;
use patchkit::port::Registry;
use patchkit_contract::core_list::{FILE, read, rewrite};
use std::path::Path;
use std::process::{Command, Stdio};

const USAGE: &str = "usage: core-list check | declare needs-this-core | declare still-runs REASON";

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
            let (mut names, mut unnamed) = (vec![], vec![]);
            for port in reg.ports.iter().filter(|p| p.port.device == info.short) {
                let built_for = order
                    .iter()
                    .all(|id| lib.get(id).is_some_and(|m| apply::compatible(m, port).is_ok()));
                if !built_for {
                    continue;
                }
                let id = port.id();
                match stocks.iter().find(|(_, p, _)| *p == id) {
                    Some((_, _, stock)) => {
                        let name = core_name::of(stock, &reg, &lib)
                            .map_err(|e| err!("{id}: the core's name: {e}"))?;
                        names.extend(name.map(core_name::text));
                    }
                    None => unnamed.push(id),
                }
            }
            let built = Built {
                hash: part_hash::of(root, &lib, info, roots)?,
                names,
                unnamed,
            };
            Ok((info.short.clone(), built))
        })
        .collect()
}

pub fn run(root: &Path, args: &[String]) -> Result<()> {
    let declaration = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["check"] => None,
        ["declare", "needs-this-core"] => Some(Declaration::NeedsThisCore),
        ["declare", "still-runs", reason] => Some(Declaration::StillRuns(reason.to_string())),
        _ => return Err(err!("{USAGE}")),
    };
    let decl = dkdecl::Decl::read(root).map_err(|e| err!("sdk/decl: {e}"))?;
    let mut records = read(&decl).map_err(|e| err!("{e}"))?;
    let all = built(root)?;
    let unnamed: Vec<&str> = all
        .iter()
        .flat_map(|(_, b)| b.unnamed.iter().map(String::as_str))
        .collect();
    if !unnamed.is_empty() {
        println!(
            "core-list: {}: no stock firmware in firmware/: the inputs are compared, not the core",
            unnamed.join(", ")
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
            println!("core-list: the flashed part matches its record");
            return Ok(());
        }
        let list: Vec<String> = changed
            .iter()
            .map(|(dev, _, why)| format!("  {dev}: {why}"))
            .collect();
        return Err(err!(
            "core-list:\n{}\nSay what this means for a device that has an older core (docs/DEVELOPMENT.md \"When the flashed part changes\").\n\
             On a computer with the stock files in firmware/, run one of:\n  \
             mise run cores:declare still-runs \"REASON\"\n  mise run cores:declare needs-this-core",
            list.join("\n")
        ));
    };
    // `needs-this-core` records the commit of the oldest core: the flashed part must be that commit's
    let head = match declaration {
        Declaration::NeedsThisCore => committed_head(root)?,
        Declaration::StillRuns(_) => String::new(),
    };
    for (dev, b, _) in &changed {
        let record = declare(records.get(dev), b, &head, &declaration)
            .map_err(|e| err!("{dev}: {e}"))?;
        println!("{dev}: {}", record.cores.join(" "));
        records.insert(dev.clone(), record);
    }
    let path = root.join(dkdecl::DIR).join(FILE);
    let text = std::fs::read_to_string(&path).map_err(|e| err!("{}: {e}", path.display()))?;
    std::fs::write(&path, rewrite(&text, &records)).map_err(|e| err!("{}: {e}", path.display()))?;
    println!("core-list: {} record(s) written", changed.len());
    if matches!(declaration, Declaration::NeedsThisCore) && !changed.is_empty() {
        // built now, while its commit is at hand (docs/DEVELOPMENT.md "The oldest core image")
        let status = Command::new("node")
            .arg("tools/nx/oldest-core-image.mjs")
            .current_dir(root)
            .status()
            .map_err(|e| err!("node: {e}"))?;
        if !status.success() {
            return Err(err!("core-list: the oldest core image was not built"));
        }
    }
    Ok(())
}

/// The commit of the tree, which must hold everything that the built flashed part was built from.
fn committed_head(root: &Path) -> Result<String> {
    if !output(root, "git", &["status", "--porcelain"])?.is_empty() {
        return Err(err!(
            "core-list: commit the change first: `needs-this-core` records the commit of the oldest core"
        ));
    }
    output(root, "git", &["rev-parse", "HEAD"])
}

/// Runs `program` in `root` and gives what it printed.
fn output(root: &Path, program: &str, args: &[&str]) -> Result<String> {
    let done = Command::new(program)
        .args(args)
        .current_dir(root)
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| err!("{program}: {e}"))?;
    if !done.status.success() {
        return Err(err!("core-list: {program} {} failed", args.join(" ")));
    }
    Ok(String::from_utf8_lossy(&done.stdout).trim().to_string())
}
