//! The signal chain tables (`packages/chain`): `patchkit gen` writes one Rust constant table for each device file that has a `[chain]` table,
//! and refuses a build where the crate's route numbers differ from the SDK's route constants. `gen --check` keeps the files current.

use crate::devgen::GenFile;
use crate::error::*;
use dkchain::{ChainData, Route};
use std::path::Path;

/// The generated tables, relative to the repository root: `<stem>.rs` for `devices/<stem>.toml`.
pub const OUT_DIR: &str = "ports/bindings/chain";

/// The tables of every device file with a `[chain]` table, and the route constants check.
pub fn generate(root: &Path) -> Result<Vec<GenFile>> {
    check_route_constants(root)?;
    let dir = root.join("devices");
    let mut stems: Vec<String> = std::fs::read_dir(&dir)
        .map_err(|e| err!("{}: {e}", dir.display()))?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.strip_suffix(".toml").map(String::from)
        })
        .collect();
    stems.sort();
    let mut files = vec![];
    for stem in stems {
        let path = dir.join(format!("{stem}.toml"));
        let text = std::fs::read_to_string(&path).map_err(|e| err!("{}: {e}", path.display()))?;
        let data =
            ChainData::from_device_toml(&text).map_err(|e| err!("devices/{stem}.toml: {e}"))?;
        if let Some(data) = data {
            let source = format!("devices/{stem}.toml");
            files.push((
                format!("{OUT_DIR}/{stem}.rs"),
                data.render(&source).map_err(|e| err!("{source}: {e}"))?,
            ));
        }
    }
    Ok(files)
}

/// The route constants of `sdk/decl/` (`DK_ROUTE_*`) are the mask bits of `dkchain::Route`. The SDK lists the routes it exposes: `Track` is
/// not exposed yet, and when it is, its constant must equal its bit too.
fn check_route_constants(root: &Path) -> Result<()> {
    let mut files = vec![];
    toml_files(&root.join(crate::sdkgen::SOURCE), &mut files)?;
    let mut found = vec![];
    for path in files {
        let text = std::fs::read_to_string(&path).map_err(|e| err!("{}: {e}", path.display()))?;
        let doc: toml::Table =
            toml::from_str(&text).map_err(|e| err!("{}: {e}", path.display()))?;
        collect(&toml::Value::Table(doc), &mut found);
    }
    for route in Route::ALL {
        let name = format!("DK_ROUTE_{}", route.name().to_uppercase());
        match found.iter().find(|(n, _)| *n == name) {
            Some((_, v)) if *v != i64::from(route.bit()) => {
                return Err(err!(
                    "{}: {name} is {v}, but dkchain::Route::{route:?} has bit {}",
                    crate::sdkgen::SOURCE,
                    route.bit()
                ));
            }
            None if route != Route::Track => {
                return Err(err!("{}: {name} is missing", crate::sdkgen::SOURCE));
            }
            _ => {}
        }
    }
    Ok(())
}

fn toml_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) -> Result<()> {
    let entries = std::fs::read_dir(dir).map_err(|e| err!("{}: {e}", dir.display()))?;
    for entry in entries {
        let path = entry.map_err(|e| err!("{}: {e}", dir.display()))?.path();
        if path.is_dir() {
            toml_files(&path, out)?;
        } else if path.extension().is_some_and(|x| x == "toml") {
            out.push(path);
        }
    }
    Ok(())
}

fn collect(v: &toml::Value, out: &mut Vec<(String, i64)>) {
    match v {
        toml::Value::Table(t) => {
            if let (Some(toml::Value::String(n)), Some(toml::Value::Integer(i))) =
                (t.get("name"), t.get("value"))
            {
                out.push((n.clone(), *i));
            }
            t.values().for_each(|c| collect(c, out));
        }
        toml::Value::Array(a) => a.iter().for_each(|c| collect(c, out)),
        _ => {}
    }
}
