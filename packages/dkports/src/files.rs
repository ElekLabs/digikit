//! The files of a port folder: `port.toml` and its concern files.

use crate::error::*;

/// The file of a port folder (`ports/<device>-<version>/`) that holds `[port]`, `[limits]` and the regions; every other `.toml` of the folder, `dsp/` included, holds the
/// anchors and hooks of one concern (tools/patchkit/port_files.py).
pub const PORT_FILE: &str = "port.toml";

#[cfg(not(target_arch = "wasm32"))]
fn concern_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) -> Result<()> {
    let rd = std::fs::read_dir(dir).map_err(|e| err!("{}: {e}", dir.display()))?;
    let mut paths: Vec<_> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            concern_files(&p, out)?;
        } else if p.extension().is_some_and(|e| e == "toml") {
            out.push(p);
        }
    }
    Ok(())
}

/// The files of the port folder `dir`: `port.toml` first, then every concern file in path order. A folder with no `port.toml` is an error.
#[cfg(not(target_arch = "wasm32"))]
pub fn port_file_paths(dir: &std::path::Path) -> Result<Vec<std::path::PathBuf>> {
    let head = dir.join(PORT_FILE);
    if !head.is_file() {
        return Err(err!(
            "port {}: {} is missing",
            port_name(dir),
            head.display()
        ));
    }
    let mut paths = vec![];
    concern_files(dir, &mut paths)?;
    paths.retain(|p| *p != head);
    paths.insert(0, head);
    Ok(paths)
}

#[cfg(not(target_arch = "wasm32"))]
fn port_name(dir: &std::path::Path) -> String {
    dir.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// One concern file (`usb`, `dsp/fx`) of the port folder `dir`. A missing file is an error naming the port and the file.
#[cfg(not(target_arch = "wasm32"))]
pub fn concern_text(dir: &std::path::Path, concern: &str) -> Result<String> {
    concern_text_opt(dir, concern)?
        .ok_or_else(|| err!("port {}: {concern}.toml is missing", port_name(dir)))
}

/// One concern file of the port folder `dir`, or `None` when the port has none: for a caller that says it allows the absence.
#[cfg(not(target_arch = "wasm32"))]
pub fn concern_text_opt(dir: &std::path::Path, concern: &str) -> Result<Option<String>> {
    let p = dir.join(format!("{concern}.toml"));
    if !p.is_file() {
        return Ok(None);
    }
    std::fs::read_to_string(&p)
        .map(Some)
        .map_err(|e| err!("{}: {e}", p.display()))
}

/// The text of the port folder `dir`: `port.toml` and then every concern file, joined into one TOML document (what `Port::parse` reads). The same anchor
/// or hook in two files is an error naming both.
#[cfg(not(target_arch = "wasm32"))]
pub fn port_text(dir: &std::path::Path) -> Result<String> {
    let mut seen: std::collections::HashMap<(&'static str, String), String> = Default::default();
    let mut text = String::new();
    for p in port_file_paths(dir)? {
        let t = std::fs::read_to_string(&p).map_err(|e| err!("{}: {e}", p.display()))?;
        let rel = p.strip_prefix(dir).unwrap_or(&p).display().to_string();
        let doc: toml::Table = t.parse().map_err(|e| err!("{}: {e}", p.display()))?;
        for kind in ["anchor", "hook"] {
            let names = doc
                .get(kind)
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten();
            for name in names.filter_map(|e| e.get("name")?.as_str()) {
                if let Some(first) = seen.insert((kind, name.to_string()), rel.clone()) {
                    return Err(err!(
                        "port {}: {kind} `{name}` is declared in {first} and in {rel}",
                        port_name(dir)
                    ));
                }
            }
        }
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&t);
    }
    Ok(text)
}

/// The ports of `ports/` (`dir`): its folders that hold a `port.toml`, in name order. `ports/fw` and `ports/bindings` are no port.
#[cfg(not(target_arch = "wasm32"))]
pub fn port_dirs(dir: &std::path::Path) -> Result<Vec<std::path::PathBuf>> {
    let rd = std::fs::read_dir(dir).map_err(|e| err!("{}: {e}", dir.display()))?;
    let mut paths: Vec<_> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    paths.sort();
    paths.retain(|p| p.join(PORT_FILE).is_file());
    Ok(paths)
}

#[cfg(test)]
mod tests;
