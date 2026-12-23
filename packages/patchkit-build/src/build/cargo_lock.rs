//! `CargoLock`: the one owner of a crate's `Cargo.lock` as the input of a Rust object build.
//!
//! The key of a Rust object (`source_sha256`) must name every byte the build reads, and the versions of the registry crates are among
//! them. The build stages the crate in a temporary tree without most of its manifest's extras (dev-dependencies, `[lints]`), so the lock
//! of the source tree is not the lock of the build: [`CargoLock::slice`] cuts out the lock entries of the staged crate's dependency
//! closure and writes them as Cargo does. That text is both the staged `Cargo.lock` (built with `--locked`, so a registry crate
//! the lock does not name fails the build instead of resolving afresh) and the lock part of the key.
//!
//! `-Zbuild-std` is not covered: Cargo resolves `core` and `compiler_builtins` from the lock that ships with the pinned toolchain's
//! `rust-src`, so they are neither in this lock nor in the slice; the toolchain pin in the key stands for them.

use crate::error::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// One `[[package]]` of a lock.
struct Package {
    name: String,
    version: String,
    source: Option<String>,
    checksum: Option<String>,
    /// The entries of `dependencies`, as the lock wrote them.
    dependencies: Vec<String>,
}

/// A crate of the build that comes from a path (the crate itself and its path dependencies): its name and the names of the packages
/// its manifest, without dev-dependencies, depends on. The lock lists dev-dependencies of such crates too; the build does not use them.
pub struct PathCrate {
    pub name: String,
    /// `0.0.0` when the manifest has none, as Cargo locks it.
    pub version: String,
    pub dependencies: BTreeSet<String>,
}

impl PathCrate {
    /// The name and the normal, build and target dependencies (by package name, so a `package = ".."` rename counts as the package)
    /// of a manifest text that has no dev-dependency tables left.
    pub fn of(manifest: &str, what: &Path) -> Result<PathCrate> {
        let doc: toml::Table =
            toml::from_str(manifest).map_err(|e| err!("{}: {e}", what.display()))?;
        let name = doc
            .get("package")
            .and_then(|p| p.get("name"))
            .and_then(|n| n.as_str())
            .ok_or_else(|| err!("{}: no package.name", what.display()))?
            .to_string();
        let version = doc
            .get("package")
            .and_then(|p| p.get("version"))
            .and_then(|v| v.as_str())
            .unwrap_or("0.0.0")
            .to_string();
        let mut dependencies = BTreeSet::new();
        let mut tables = vec![];
        for key in ["dependencies", "build-dependencies"] {
            tables.extend(doc.get(key).and_then(|t| t.as_table()));
        }
        for target in doc
            .get("target")
            .and_then(|t| t.as_table())
            .into_iter()
            .flat_map(|t| t.values())
        {
            for key in ["dependencies", "build-dependencies"] {
                tables.extend(target.get(key).and_then(|t| t.as_table()));
            }
        }
        for table in tables {
            for (key, spec) in table {
                let real = spec.get("package").and_then(|p| p.as_str()).unwrap_or(key);
                dependencies.insert(real.to_string());
            }
        }
        Ok(PathCrate {
            name,
            version,
            dependencies,
        })
    }
}

pub struct CargoLock {
    version: i64,
    packages: Vec<Package>,
}

impl CargoLock {
    /// The `Cargo.lock` in `dir`. A crate without one fails: the build never resolves registry crates by itself.
    pub fn read(dir: &Path) -> Result<CargoLock> {
        let file = dir.join("Cargo.lock");
        let text = std::fs::read_to_string(&file).map_err(|e| {
            err!(
                "{}: {e} (a Rust object builds from a committed lock: run `cargo generate-lockfile` in {})",
                file.display(),
                dir.display()
            )
        })?;
        CargoLock::parse(&text, &file)
    }

    pub fn parse(text: &str, what: &Path) -> Result<CargoLock> {
        let doc: toml::Table = toml::from_str(text).map_err(|e| err!("{}: {e}", what.display()))?;
        // Versions 3 and 4 are the ones the pinned toolchain's cargo reads and writes the way `slice` does.
        let version = match doc.get("version").and_then(|v| v.as_integer()) {
            Some(v @ (3 | 4)) => v,
            other => {
                return Err(err!(
                    "{}: Cargo.lock version {other:?} is not supported (3 or 4): regenerate it with the pinned toolchain's cargo (`cargo generate-lockfile` beside the manifest)",
                    what.display()
                ));
            }
        };
        for key in ["patch", "metadata"] {
            if doc.contains_key(key) {
                return Err(err!(
                    "{}: Cargo.lock has a [{key}] table, which the build's lock slice does not carry: remove it with `cargo generate-lockfile`",
                    what.display()
                ));
            }
        }
        let str_of = |t: &toml::Table, k: &str| t.get(k).and_then(|v| v.as_str()).map(String::from);
        let mut packages = vec![];
        for p in doc
            .get("package")
            .and_then(|p| p.as_array())
            .into_iter()
            .flatten()
        {
            let p = p
                .as_table()
                .ok_or_else(|| err!("{}: a package is not a table", what.display()))?;
            let field = |k: &str| {
                str_of(p, k).ok_or_else(|| err!("{}: a package has no {k}", what.display()))
            };
            packages.push(Package {
                name: field("name")?,
                version: field("version")?,
                source: str_of(p, "source"),
                checksum: str_of(p, "checksum"),
                dependencies: p
                    .get("dependencies")
                    .and_then(|d| d.as_array())
                    .into_iter()
                    .flatten()
                    .filter_map(|d| d.as_str().map(String::from))
                    .collect(),
            });
        }
        Ok(CargoLock { version, packages })
    }

    /// The one package from a path (no source) with this name and version.
    fn path_package(&self, name: &str, version: &str) -> Result<usize> {
        let hits: Vec<usize> = (0..self.packages.len())
            .filter(|&i| {
                let p = &self.packages[i];
                p.source.is_none() && p.name == name && p.version == version
            })
            .collect();
        match hits[..] {
            [i] => Ok(i),
            [] => Err(err!(
                "Cargo.lock has no path package {name} {version}: run `cargo generate-lockfile` beside the manifest"
            )),
            _ => Err(err!("Cargo.lock has {name} {version} from a path twice")),
        }
    }

    /// The package a `dependencies` entry (`name`, `name version` or `name version (source)`) names.
    fn resolve(&self, entry: &str) -> Result<usize> {
        let (head, source) = match entry.split_once(" (") {
            Some((h, s)) => (h, Some(s.trim_end_matches(')'))),
            None => (entry, None),
        };
        let (name, version) = match head.split_once(' ') {
            Some((n, v)) => (n, Some(v)),
            None => (head, None),
        };
        let hits: Vec<usize> = (0..self.packages.len())
            .filter(|&i| {
                let p = &self.packages[i];
                p.name == name
                    && version.is_none_or(|v| p.version == v)
                    && source.is_none_or(|s| p.source.as_deref() == Some(s))
            })
            .collect();
        match hits[..] {
            [i] => Ok(i),
            [] => Err(err!("Cargo.lock names {entry:?} but has no such package")),
            _ => Err(err!("Cargo.lock entry {entry:?} is ambiguous")),
        }
    }

    /// The lock of the build of crate `root`: the packages of its dependency closure, as Cargo writes a lock. `path_crates` are the crate
    /// and its path dependencies; the edges of those come from their manifests (the lock also has their dev-dependencies), the edges of
    /// registry packages from the lock. The same lock and crates always give the same text, whatever the order of the lock's entries.
    pub fn slice(&self, path_crates: &[PathCrate]) -> Result<String> {
        let root = path_crates
            .first()
            .ok_or_else(|| err!("a lock slice needs the crate it is for"))?;
        let start = self.path_package(&root.name, &root.version)?;
        let mut edges: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        let mut todo = vec![start];
        while let Some(i) = todo.pop() {
            if edges.contains_key(&i) {
                continue;
            }
            let p = &self.packages[i];
            let own = match &p.source {
                None => {
                    let hits: Vec<&PathCrate> = path_crates
                        .iter()
                        .filter(|c| c.name == p.name && c.version == p.version)
                        .collect();
                    match hits[..] {
                        [c] => Some(c),
                        [] => {
                            return Err(err!(
                                "Cargo.lock needs path crate {} {}, which the build does not stage",
                                p.name,
                                p.version
                            ));
                        }
                        _ => {
                            return Err(err!(
                                "the build stages two path crates named {} {}: the lock cannot tell them apart",
                                p.name,
                                p.version
                            ));
                        }
                    }
                }
                Some(_) => None,
            };
            let mut deps = vec![];
            for entry in &p.dependencies {
                let d = self.resolve(entry)?;
                if own.is_none_or(|c| c.dependencies.contains(&self.packages[d].name)) {
                    deps.push(d);
                    todo.push(d);
                }
            }
            edges.insert(i, deps);
        }
        let mut order: Vec<usize> = edges.keys().copied().collect();
        order.sort_by_key(|&i| self.sort_key(i));
        let mut out = format!(
            "# This file is automatically @generated by Cargo.\n# It is not intended for manual editing.\nversion = {}\n",
            self.version
        );
        for &i in &order {
            let p = &self.packages[i];
            out.push_str(&format!(
                "\n[[package]]\nname = \"{}\"\nversion = \"{}\"\n",
                p.name, p.version
            ));
            if let Some(s) = &p.source {
                out.push_str(&format!("source = \"{s}\"\n"));
            }
            if let Some(c) = &p.checksum {
                out.push_str(&format!("checksum = \"{c}\"\n"));
            }
            let mut deps = edges[&i].clone();
            deps.sort_by_key(|&d| self.sort_key(d));
            deps.dedup();
            if !deps.is_empty() {
                out.push_str("dependencies = [\n");
                for d in deps {
                    out.push_str(&format!(" \"{}\",\n", self.entry_in(d, &order)));
                }
                out.push_str("]\n");
            }
        }
        Ok(out)
    }

    /// Cargo's order: name, then version (numbers as numbers), then source.
    fn sort_key(&self, i: usize) -> (String, Vec<u64>, String, Option<String>) {
        let p = &self.packages[i];
        let core = p.version.split(['-', '+']).next().unwrap_or("");
        let nums = core.split('.').map(|n| n.parse().unwrap_or(0)).collect();
        (p.name.clone(), nums, p.version.clone(), p.source.clone())
    }

    /// How a `dependencies` entry names package `d` among the packages `in_set`: as short as stays unambiguous, as Cargo does.
    fn entry_in(&self, d: usize, in_set: &[usize]) -> String {
        let p = &self.packages[d];
        let same_name: Vec<&usize> = in_set
            .iter()
            .filter(|&&i| self.packages[i].name == p.name)
            .collect();
        if same_name.len() == 1 {
            return p.name.clone();
        }
        let same_version = same_name
            .iter()
            .filter(|&&&i| self.packages[i].version == p.version)
            .count();
        match (&p.source, same_version) {
            (_, 1) | (None, _) => format!("{} {}", p.name, p.version),
            (Some(s), _) => format!("{} {} ({s})", p.name, p.version),
        }
    }
}

#[cfg(test)]
mod tests;
