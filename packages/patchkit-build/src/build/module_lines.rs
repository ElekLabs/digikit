//! `patchkit lines MODULE...` and `patchkit lines --plan PLAN`: the source lines of ColdFire code, as ranges of addresses.
//!
//! The Rust object or the C sources of a module are built again with line tables (a target dir of its own for Rust, `-g1` for C: the side
//! build). The shipped build is untouched (the packaged bytes do not change); the side build is used only for mapping, and only the sections
//! it reproduces byte for byte are placed. Its line table is then placed with the section places of the module's link at base 0, the layout
//! that `pack --addrmap` writes the module map from, so an address of the load table (`addr - base`) finds its line. For the resident runtime
//! (`--plan`) the places are those of the link at the base `apply` chose for each object, so the ranges hold absolute addresses. File names are repository-relative; code of other files (the standard library) has no range. Assembly sources have
//! no table: their code is on functions only.

use super::lines::LineTable;
use super::toolchain::{self as tc, Env};
use super::{
    ModuleToml, ObjectToml, cf, kind_of, manifest, read_cached_named, read_cached_object, rust,
    workbench,
};
use crate::dko::Dko;
use crate::error::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// One range of code and the source line it came from: `(start, end, repository-relative file, line)`.
type Range = (u64, u64, String, u32);

/// An object of a module that has a line table: Rust, or C (with or without assembly beside it).
fn has_lines(o: &ObjectToml) -> bool {
    match kind_of(&o.sources) {
        super::Kind::Rust => true,
        super::Kind::Cf => o.sources.iter().any(|s| s.ends_with(".c")),
        super::Kind::Sharc | super::Kind::Shared => false,
    }
}

/// The side build of one object: the shipped object, the sections the side build reproduced byte for byte, and its line table.
struct Side {
    shipped: Dko,
    same: BTreeSet<String>,
    table: LineTable,
    roots: Vec<(PathBuf, PathBuf)>,
}

impl Side {
    fn text_sections(&self) -> impl Iterator<Item = &str> {
        self.shipped
            .sections
            .iter()
            .filter(|s| s.kind == "text")
            .map(|s| s.name.as_str())
    }

    /// The code sections the side build did not reproduce: they keep no lines (their offsets would name other instructions).
    fn unmapped(&self) -> usize {
        self.text_sections()
            .filter(|n| !self.same.contains(*n))
            .count()
    }
}

fn side_build(
    env: &Env,
    moddir: &Path,
    m: &ModuleToml,
    header: Option<&workbench::Header>,
    o: &ObjectToml,
) -> Result<Side> {
    let paths = m.source_paths(moddir, o, header);
    let (proto, table, roots) = if kind_of(&o.sources) == super::Kind::Rust {
        let (canonical, mut table, roots) = rust::object_lines(env, &paths[0], &o.cargo_flags())?;
        // the table names the sections as the compiler did; the object is canonical
        let canonical_of: BTreeMap<&str, &str> = canonical
            .names
            .sections
            .iter()
            .map(|(c, old)| (old.as_str(), c.as_str()))
            .collect();
        for r in &mut table.ranges {
            if let Some(c) = canonical_of.get(r.section.as_str()) {
                r.section = c.to_string();
            }
        }
        (canonical.proto, table, roots)
    } else {
        let (proto, table) = cf::object_lines(
            env,
            &paths,
            &super::cf_module_include_dirs(env, moddir, header),
            m.is_content(),
            m.generated_glyphs(o, header),
            &m.role(o),
        )?;
        (proto, table, vec![])
    };
    let shipped = Dko::parse(&read_cached_object(env, moddir, m, &o.path)?)?;
    let fresh = cf::dko_from_proto(&proto, shipped.toolchain.clone(), m.interrupt(o)?)?;
    // line tables nudge the code generator: a few functions come out with other instructions. Every section of the shipped object that the
    // side build reproduced byte for byte is placed.
    let same = fresh
        .sections
        .iter()
        .filter(|s| shipped.sections.iter().any(|t| t == *s))
        .map(|s| s.name.clone())
        .collect();
    let side = Side {
        shipped,
        same,
        table,
        roots,
    };
    let (unmapped, all) = (side.unmapped(), side.text_sections().count());
    if unmapped > 0 {
        eprintln!(
            "{}: {} of {all} code sections differ in the line-table build and have no lines",
            o.path, unmapped
        );
    }
    Ok(side)
}

/// The objects of a module that a line table is made of: those with lines that `device` gets (every one without a device).
fn lined<'a>(m: &'a ModuleToml, device: Option<&str>) -> Vec<&'a ObjectToml> {
    m.built()
        .filter(|o| has_lines(o) && device.is_none_or(|d| o.on(d)))
        .collect()
}

/// The `<out>/<module id with / as ->.lines.json` of one module. A module with several lined objects needs `device`: the table holds the
/// objects that device runs (the main machines object and the peer object on a Syntakt), each at its own places, and is named `<id>.<device>.lines.json`.
pub fn write(env: &Env, moddir: &Path, out: &Path, device: Option<&str>) -> Result<PathBuf> {
    let m = manifest(moddir)?;
    let header = m.workbench_header(&env.root, moddir)?;
    let objects = lined(&m, device);
    let name = match (objects.len(), device) {
        (0, _) => return Err(err!("{}: needs a Rust or C object", m.id())),
        (1, _) => m.id().replace('/', "-"),
        (_, Some(d)) => format!("{}.{d}", m.id().replace('/', "-")),
        (_, None) => {
            return Err(err!(
                "{}: has several Rust or C objects: name a device",
                m.id()
            ));
        }
    };
    let (mut ranges, mut unmapped) = (vec![], 0);
    for o in objects {
        let side = side_build(env, moddir, &m, header.as_ref(), o)?;
        let places = crate::addrmap::section_places(&side.shipped)?
            .into_iter()
            .filter(|(name, _)| side.same.contains(name))
            .collect();
        ranges.extend(placed(env, &side, &places));
        unmapped += side.unmapped();
    }
    reproduced(m.id(), ranges.len(), unmapped)?;
    let file = out.join(format!("{name}.lines.json"));
    write_json(&file, ranges, unmapped)?;
    Ok(file)
}

/// A table of a module whose code the side build reproduced nowhere (every section differs: a build setting that names symbols or lays out code
/// differently) is an error: an empty table would read as "the module ran no line of the repository".
fn reproduced(id: &str, ranges: usize, unmapped: usize) -> Result<()> {
    if ranges == 0 && unmapped > 0 {
        return Err(err!(
            "{id}: the line-table build reproduced none of the {unmapped} code sections of the shipped object, so no line can be placed"
        ));
    }
    Ok(())
}

/// `<out>/runtime-<first 8 hex digits of the image's sha256>.lines.json`: the lines of every module of the image a plan describes
/// (`patchkit apply --plan`, with the address map beside it), at the addresses `apply` placed their sections: the plan's symbols name the
/// place of some section of an object, which gives its base, and the object is taken as placed there when each of its functions is in the
/// address map at that address. A section the side build did not reproduce has no lines.
pub fn write_plan(env: &Env, plan: &Path, out: &Path) -> Result<PathBuf> {
    let text = tc::read_text(plan)?;
    let plan_json: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| err!("{}: {e}", plan.display()))?;
    let sha = plan_json["output"]["syx_sha256"]
        .as_str()
        .ok_or_else(|| err!("{}: no output.syx_sha256", plan.display()))?;
    let symbols = plan_json["symbols"]
        .as_object()
        .ok_or_else(|| err!("{}: no symbols", plan.display()))?;
    let owners: Vec<String> = plan_json["modules"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(String::from))
        .collect();
    let ids: Vec<String> = owners
        .iter()
        .map(|o| o.split('@').next().unwrap_or(o).to_string())
        .collect();
    // the functions of the image, as `apply` named them: an object is placed where every one of its own functions is
    let map_file = plan.with_extension("").with_extension("addrmap.json");
    let map: serde_json::Value = serde_json::from_str(&tc::read_text(&map_file)?)
        .map_err(|e| err!("{}: {e}", map_file.display()))?;
    let named: BTreeSet<(&str, u64)> = map["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| Some((e["name"].as_str()?, e["addr"].as_u64()?)))
        .collect();
    let mut ranges: Vec<Range> = vec![];
    let mut unmapped = 0;
    for ((id, dir), owner) in super::module_dirs(&env.root, &ids)?.iter().zip(&owners) {
        let m = manifest(dir)?;
        let header = m.workbench_header(&env.root, dir)?;
        let at = |name: &str| symbols.get(&format!("{owner}:.sec.{name}"))?.as_u64();
        let mut count = 0;
        for o in m.built().filter(|o| has_lines(o)) {
            // named as `apply` named the plan's symbols
            let shipped = read_cached_named(env, dir, &m, &o.path)?;
            // the base: some section of the object has a symbol of the plan (not every one has)
            let zero = crate::addrmap::section_places(&shipped)?;
            let Some(base) = shipped
                .sections
                .iter()
                .find_map(|s| at(&s.name)?.checked_sub(*zero.get(&s.name)?))
            else {
                continue;
            };
            // a wrong base (a section name that another object has too) does not link
            let Ok(entries) = crate::addrmap::text_entries_at(&shipped, base) else {
                continue;
            };
            if entries.is_empty()
                || !entries
                    .iter()
                    .all(|e| named.contains(&(e.name.as_str(), e.addr)))
            {
                continue; // the sections' names are those of another object (another device, another part of the package)
            }
            let side = side_build(env, dir, &m, header.as_ref(), o)?;
            // the side build's sections are the object's own (canonical) names, at the places the plan's names found
            let places: BTreeMap<String, u64> =
                crate::addrmap::section_places_at(&side.shipped, base)?
                    .into_iter()
                    .filter(|(name, _)| side.same.contains(name))
                    .collect();
            unmapped += side
                .text_sections()
                .filter(|n| !places.contains_key(*n))
                .count();
            ranges.extend(placed(env, &side, &places));
            count += 1;
        }
        eprintln!("{id}: {count} objects placed");
    }
    let file = out.join(format!("runtime-{}.lines.json", &sha[..8]));
    write_json(&file, ranges, unmapped)?;
    Ok(file)
}

fn write_json(file: &Path, mut ranges: Vec<Range>, unmapped: usize) -> Result<()> {
    ranges.sort();
    let mut files: Vec<String> = vec![];
    let ranges: Vec<(u64, u64, usize, u32)> = ranges
        .into_iter()
        .map(|(start, end, name, line)| {
            let at = files.iter().position(|f| *f == name).unwrap_or_else(|| {
                files.push(name);
                files.len() - 1
            });
            (start, end, at, line)
        })
        .collect();
    let json =
        serde_json::json!({ "files": files, "ranges": ranges, "unmapped_sections": unmapped });
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| err!("{}: {e}", dir.display()))?;
    }
    std::fs::write(file, json.to_string()).map_err(|e| err!("{}: {e}", file.display()))
}

/// The ranges of an object's line table at the given section places (sections with no place have none), with repository-relative file names;
/// code of files outside the repository has no range.
fn placed(env: &Env, side: &Side, places: &BTreeMap<String, u64>) -> Vec<Range> {
    let (table, roots) = (&side.table, &side.roots);
    let canon = |p: &Path| tc::canon(p).display().to_string();
    // the relative names of the table are from the working directory of the compiler: the first root is the crate that was built (Rust),
    // the directory this process runs in is where gcc ran (C)
    let work = roots.first().map_or_else(
        || canon(&std::env::current_dir().unwrap_or_default()),
        |(from, _)| from.display().to_string(),
    );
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
            }
            .replace("/./", "/");
            let mapped = roots
                .iter()
                .find_map(|(from, to)| f.strip_prefix(from.as_str()).map(|r| format!("{to}{r}")))
                .unwrap_or(f);
            mapped.strip_prefix(&format!("{repo}/")).map(String::from)
        })
        .collect();
    table
        .ranges
        .iter()
        .filter_map(|r| {
            let at = *places.get(&r.section)?;
            let file = relative[r.file as usize].clone()?;
            Some((at + u64::from(r.start), at + u64::from(r.end), file, r.line))
        })
        .collect()
}

#[cfg(test)]
mod tests;
