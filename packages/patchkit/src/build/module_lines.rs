//! `patchkit lines MODULE...`: the source lines of a module's ColdFire code, as ranges of module-relative addresses.
//!
//! The Rust object of the module is built again with line tables in a target dir of its own. The shipped build is untouched (the packaged
//! bytes do not change); this one is a side build used only for mapping, and only the sections it reproduces byte for byte are placed. Its
//! line table is then placed with the section places of the module's link at base 0, the layout that `pack --addrmap` writes the module map
//! from, so an address of the load table (`addr - base`) finds its line. File names are repository-relative; code of other files (the
//! standard library) has no range.

use super::lines::LineTable;
use super::toolchain::{self as tc, Env};
use super::{cf, manifest, read_cached_object, rust};
use crate::dko::Dko;
use crate::error::*;
use std::path::{Path, PathBuf};

/// The `<out>/<module id with / as ->.lines.json` of one module.
pub fn write(env: &Env, moddir: &Path, out: &Path) -> Result<PathBuf> {
    let m = manifest(moddir)?;
    let header = m.workbench_header(&env.root, moddir)?;
    let mut rust_objects = m
        .built()
        .filter(|o| super::kind_of(&o.sources) == super::Kind::Rust);
    let (Some(o), None) = (rust_objects.next(), rust_objects.next()) else {
        return Err(err!("{}: needs exactly one Rust object", m.id()));
    };
    let paths = m.source_paths(moddir, o, header.as_ref());
    let (proto, table, roots) = rust::object_lines(env, &paths[0], &o.cargo_flags())?;
    let shipped = Dko::parse(&read_cached_object(env, moddir, &m, &o.path)?)?;
    let fresh = cf::dko_from_proto(
        &proto,
        shipped.source_sha256.clone(),
        shipped.toolchain.clone(),
    )?;
    // line tables nudge the code generator: a few functions come out with other instructions. Those sections keep no lines (their offsets would
    // name other instructions); every section of the shipped object that the side build reproduced byte for byte is placed as `pack` places it.
    let same: std::collections::BTreeSet<&str> = fresh
        .sections
        .iter()
        .filter(|s| shipped.sections.iter().any(|t| t == *s))
        .map(|s| s.name.as_str())
        .collect();
    let unmapped: Vec<&str> = shipped
        .sections
        .iter()
        .filter(|s| s.kind == "text" && !same.contains(s.name.as_str()))
        .map(|s| s.name.as_str())
        .collect();
    if !unmapped.is_empty() {
        eprintln!(
            "{}: {} of {} code sections differ in the line-table build and have no lines",
            m.id(),
            unmapped.len(),
            shipped.sections.iter().filter(|s| s.kind == "text").count()
        );
    }
    let places = crate::addrmap::section_places(&shipped)?;
    let json = placed(env, &table, &roots, &places, &same, unmapped.len());
    std::fs::create_dir_all(out).map_err(|e| err!("{}: {e}", out.display()))?;
    let file = out.join(format!("{}.lines.json", m.id().replace('/', "-")));
    std::fs::write(&file, json.to_string()).map_err(|e| err!("{}: {e}", file.display()))?;
    Ok(file)
}

/// `{"files": [path...], "ranges": [[start, end, file, line]...], "unmapped_sections": N}`: addresses relative to the module's load address, sorted.
fn placed(
    env: &Env,
    table: &LineTable,
    roots: &[(PathBuf, PathBuf)],
    places: &std::collections::BTreeMap<String, u64>,
    keep: &std::collections::BTreeSet<&str>,
    unmapped: usize,
) -> serde_json::Value {
    let canon = |p: &Path| tc::canon(p).display().to_string();
    // the first root is the crate that was built: its directory is the working directory, which the relative names of the table are from
    let work = roots
        .first()
        .map(|(from, _)| from.display().to_string())
        .unwrap_or_default();
    let mut roots: Vec<(String, String)> = roots
        .iter()
        .flat_map(|(from, to)| {
            let from = from.display().to_string();
            // a temporary directory is seen as /var and /private/var
            let alt = from.strip_prefix("/private").map(String::from);
            [Some(from), alt]
                .into_iter()
                .flatten()
                .map(|f| (f, canon(to)))
                .collect::<Vec<_>>()
        })
        .collect();
    // the innermost copy first: `crate/.deps/0-sdk` before `crate`
    roots.sort_by_key(|(from, _)| std::cmp::Reverse(from.len()));
    let repo = env.root.display().to_string();
    let relative: Vec<Option<String>> = table
        .files
        .iter()
        .map(|f| {
            let f = if f.starts_with('/') {
                f.clone()
            } else {
                format!("{work}/{f}")
            };
            let mapped = roots
                .iter()
                .find_map(|(from, to)| f.strip_prefix(from.as_str()).map(|r| format!("{to}{r}")))
                .unwrap_or(f);
            mapped.strip_prefix(&format!("{repo}/")).map(String::from)
        })
        .collect();
    let mut files: Vec<String> = vec![];
    let mut index: Vec<Option<usize>> = vec![];
    for r in &relative {
        index.push(r.as_ref().map(|name| {
            files.iter().position(|f| f == name).unwrap_or_else(|| {
                files.push(name.clone());
                files.len() - 1
            })
        }));
    }
    let mut ranges: Vec<(u64, u64, usize, u32)> = table
        .ranges
        .iter()
        .filter_map(|r| {
            let at = *places
                .get(&r.section)
                .filter(|_| keep.contains(r.section.as_str()))?;
            let file = index[r.file as usize]?;
            Some((at + u64::from(r.start), at + u64::from(r.end), file, r.line))
        })
        .collect();
    ranges.sort();
    serde_json::json!({ "files": files, "ranges": ranges, "unmapped_sections": unmapped })
}
