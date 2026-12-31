//! `patchkit sdk-split`: the one-shot conversion of an `sdk.toml` into the folder `sdk/decl/` (docs/plans/one-to-one-declarations.md, step 5b).
//!
//! REMOVAL: delete this file, its `mod` line and the `sdk-split` command of `main.rs` one week after the folder lands, and in any case by 2026-12-24 (a branch
//! still holding `sdk/sdk.toml` edits by then splits it from the file at the merge base's successor in `git log -- sdk/sdk.toml`). Until then it is the way to carry them across:
//!
//! ```text
//! patchkit sdk-split --from <branch's sdk.toml> --to <scratch dir>     # the branch's contract, as files
//! patchkit sdk-split --from <its merge base's sdk.toml> --to <other dir>
//! git diff --no-index <other dir> <scratch dir> | git apply --directory=sdk/decl -p2   # the branch's hunks, per file
//! ```
//!
//! With no arguments it converts `sdk/sdk.toml` to `sdk/decl/` in the repository and removes `sdk/sdk.toml`; on a tree that is already split
//! (no `sdk/sdk.toml`) it changes nothing, and a file whose text is already as the conversion writes it is left alone. The routing is a function of
//! the table alone, so the same text always gives the same files, and the conversion checks that the files read back as the same document.

use crate::error::*;
use dkdecl::chunk::{Chunk, chunks};
use dkdecl::{DIR, Decl, IMPORT_ORDER};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The file (relative to `sdk/decl/`) of a table.
fn route(c: &Chunk) -> Result<String> {
    let file = match c.top() {
        "runtime" | "declaration_tables" => "version.toml".to_string(),
        "load" | "format" | "spans" | "flash" => "runtime.toml".to_string(),
        "service" | "core_table" | "core_pool" => "services.toml".to_string(),
        "keys" | "limits" | "settings" | "records" | "log" | "machine" | "fx" | "sample"
        | "page" | "dsp" => format!("{}.toml", c.top()),
        "handle" => "imports/handles.toml".to_string(),
        "import" => format!("imports/{}.toml", c.string("service").unwrap_or("helpers")),
        "protocol" => match c.path.get(1) {
            Some(sub) => format!("protocol/{sub}.toml"),
            None => "protocol/version.toml".to_string(),
        },
        other => return Err(err!("sdk.toml: the table [{other}] has no file in {DIR}")),
    };
    Ok(file)
}

/// The folder of `text`, the contents of an `sdk.toml`.
pub fn split(text: &str) -> Result<Decl> {
    let mut files: BTreeMap<String, String> = BTreeMap::new();
    let mut order = vec![];
    for c in chunks(text) {
        if c.top() == "import" {
            let name = c
                .name()
                .ok_or_else(|| err!("sdk.toml: an [[import]] has no name"))?;
            order.push(format!("{name:?}"));
        }
        files.entry(route(&c)?).or_default().push_str(&c.text);
    }
    let mut list = String::from(
        "# Every `[[import]]` name of imports/*.toml once, in the order of the runtime's own tables (`BUILTIN_NAMES`, the optional-import tables), generated from this list and rebuilt with the runtime. A module names its imports in its header and the loader binds them by name, so the order is not part of the module ABI. Append at the end to add one.\norder = [\n",
    );
    for n in &order {
        list.push_str(&format!("    {n},\n"));
    }
    list.push_str("]\n");
    files.insert(IMPORT_ORDER.to_string(), list);
    let decl = Decl::from_files(files, []); // an sdk.toml holds its log kinds as tables: no schemas
    let before: toml::Table = text.parse().map_err(|e| err!("sdk.toml: {e}"))?;
    let after: toml::Table = decl
        .text()?
        .parse()
        .map_err(|e| err!("{DIR}: the files do not read back: {e}"))?;
    if before != after {
        return Err(err!("{DIR}: the files read back as another document"));
    }
    Ok(decl)
}

/// `patchkit sdk-split [--from FILE] [--to DIR]`, the paths relative to the repository root unless absolute.
pub fn run(root: &Path, args: &[String]) -> Result<()> {
    let (mut from, mut to) = (None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let v = it.next().map(PathBuf::from);
        match a.as_str() {
            "--from" => from = v,
            "--to" => to = v,
            _ => return Err(err!("usage: patchkit sdk-split [--from FILE] [--to DIR]")),
        }
    }
    let in_place = from.is_none() && to.is_none();
    let from = root.join(from.unwrap_or_else(|| "sdk/sdk.toml".into()));
    let to = root.join(to.unwrap_or_else(|| DIR.into()));
    if !from.exists() {
        if in_place && to.exists() {
            println!("{DIR} exists and sdk/sdk.toml does not: nothing to do");
            return Ok(());
        }
        return Err(err!("{}: no such file", from.display()));
    }
    let text = std::fs::read_to_string(&from).map_err(|e| err!("{}: {e}", from.display()))?;
    let decl = split(&text)?;
    let mut changed = 0;
    for (rel, text) in decl.files() {
        let path = to.join(rel);
        if std::fs::read_to_string(&path).is_ok_and(|old| old == text) {
            continue;
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| err!("{}: {e}", dir.display()))?;
        }
        std::fs::write(&path, text).map_err(|e| err!("{}: {e}", path.display()))?;
        println!("wrote    {}", path.display());
        changed += 1;
    }
    if in_place {
        std::fs::remove_file(&from).map_err(|e| err!("{}: {e}", from.display()))?;
        println!("removed  {}", from.display());
    }
    println!("{changed} file(s) written");
    Ok(())
}
