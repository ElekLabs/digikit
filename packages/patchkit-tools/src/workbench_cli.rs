//! `patchkit-tools workbench-ts MODDIR [--write|--check]`: the generated files of a module that are committed in `workbench/gen/` (the library is
//! `patchkit::build::workbench_gen_files`; `--write` removes the files patchkit generated before and no longer generates, `--check` reports them): from `workbench.toml` the settings TypeScript and the descriptor header, from `generators/*/` the generators
//! TypeScript and the C of the generators (parameters, wrappers, table), and from `workbench/*.proto` the protobuf-es files and the methods list
//! and the C header of the query structs (`build::wire::WireFiles`). The host tests of the module compile the C from there.

use patchkit::build::wire::WireFiles;
use patchkit::build::{GenFile, workbench_gen_files};
use patchkit::error::{Error, Result};
use std::path::Path;

const USAGE: &str = "usage: patchkit-tools workbench-ts MODDIR [--write|--check]";

pub fn run(root: &Path, rest: &[String]) -> Result<()> {
    let mut dirs = vec![];
    let (mut write, mut check) = (false, false);
    for arg in rest {
        match arg.as_str() {
            "--write" => write = true,
            "--check" => check = true,
            flag if flag.starts_with("--") => return Err(Error(USAGE.into())),
            dir => dirs.push(dir),
        }
    }
    let [dir] = dirs[..] else {
        return Err(Error(USAGE.into()));
    };
    if write && check {
        return Err(Error(USAGE.into()));
    }
    let dir = Path::new(dir);
    let files = workbench_gen_files(dir)?;
    let wire = WireFiles::read(root, dir)?;
    let wire_paths: Vec<&Path> = wire.iter().flat_map(WireFiles::paths).collect();
    if write {
        // the wire files first: they refuse a removed or reordered method before anything is written
        if let Some(wire) = &wire {
            wire.write()?;
        }
        files.iter().try_for_each(|file| file.write())?;
        GenFile::remove_leftovers(dir, &files, &wire_paths)
    } else if check {
        let mut stale: Vec<String> = vec![];
        stale.extend(
            files
                .iter()
                .filter(|f| !f.is_current())
                .map(|f| f.path().display().to_string()),
        );
        stale.extend(
            GenFile::leftovers(dir, &files, &wire_paths)
                .iter()
                .map(|p| p.display().to_string()),
        );
        if let Some(wire) = &wire {
            stale.extend(wire.stale().iter().map(|p| p.display().to_string()));
        }
        if stale.is_empty() {
            Ok(())
        } else {
            Err(Error(format!(
                "{} missing, out of date or no longer generated: run patchkit-tools workbench-ts {} --write",
                stale.join(", "),
                dir.display()
            )))
        }
    } else {
        for file in &files {
            println!("{}", file.path().display());
        }
        if let Some(wire) = &wire {
            for path in wire.paths() {
                println!("{}", path.display());
            }
        }
        Ok(())
    }
}
