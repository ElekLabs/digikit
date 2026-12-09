//! What a module takes from the glyph data: does a C or assembly file of its folder include `dk_glyphs.h`, and which `dk_glyph_*` names do
//! its sources spell. Only a module that includes the header gets the glyph source compiled with it, so a module that draws no glyph gets
//! no extra object and no run of node. The names are the link roots of the glyph source: an object links the glyphs the whole module
//! names, not only those its own object leaves undefined.

use super::generated::HEADER;
use std::collections::BTreeSet;
use std::path::Path;

/// Folders that hold build output or other trees, not the module's sources.
const SKIP: [&str; 4] = ["build", "target", "node_modules", "out"];

/// The module's own tests are not module sources.
const TESTS: &str = "tests";

/// The glyph data a module's sources use.
#[derive(Default)]
pub struct Uses {
    /// A source has a real `#include` of the header.
    pub includes: bool,
    /// Every identifier `dk_glyph_<...>` in the C sources and headers (more than the glyphs: the linker keeps those the glyph source defines).
    pub names: Vec<String>,
}

/// The glyph data the files of a module folder use, from the folder on disk.
pub fn uses_of(dir: &Path) -> Uses {
    let mut files = vec![];
    collect(dir, "", &mut files);
    uses_of_files(&files)
}

/// The glyph data the sources use: `(path below the module folder, text)` of each file. Files of the folders a build does not read (output,
/// the module's own tests) and files that are not C or assembly are left out, whatever the caller passes.
pub fn uses_of_files(files: &[(String, String)]) -> Uses {
    let mut names = BTreeSet::new();
    let mut includes = false;
    for (path, text) in files {
        let parts: Vec<&str> = path.split('/').collect();
        let (name, dirs) = parts.split_last().unwrap_or((&"", &[]));
        let skipped = dirs.iter().enumerate().any(|(i, d)| skips_dir(d, i == 0));
        if skipped || !is_source(name) {
            continue;
        }
        includes |= text.lines().any(includes_header);
        glyph_names(text, &mut names);
    }
    Uses {
        includes,
        names: names.into_iter().collect(),
    }
}

fn skips_dir(name: &str, top: bool) -> bool {
    name.starts_with('.') || SKIP.contains(&name) || (top && name == TESTS)
}

fn is_source(name: &str) -> bool {
    [".c", ".h", ".s", ".S"].iter().any(|x| name.ends_with(x))
}

fn collect(dir: &Path, rel: &str, files: &mut Vec<(String, String)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let path = e.path();
        let name = e.file_name();
        let name = name.to_string_lossy();
        let rel = if rel.is_empty() {
            name.to_string()
        } else {
            format!("{rel}/{name}")
        };
        if path.is_dir() {
            if !skips_dir(&name, rel == *name) {
                collect(&path, &rel, files);
            }
        } else if is_source(&name)
            && let Ok(text) = std::fs::read_to_string(&path)
        {
            files.push((rel, text));
        }
    }
}

/// `#include <dk_glyphs.h>` or `#include "dk_glyphs.h"`, with optional blanks around the `#`.
fn includes_header(line: &str) -> bool {
    let Some(rest) = line.trim_start().strip_prefix('#') else {
        return false;
    };
    let Some(rest) = rest.trim_start().strip_prefix("include") else {
        return false;
    };
    let rest = rest.trim_start();
    [format!("<{HEADER}>"), format!("\"{HEADER}\"")]
        .iter()
        .any(|spelled| rest.starts_with(spelled.as_str()))
}

fn glyph_names(text: &str, names: &mut BTreeSet<String>) {
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    for word in text.split(|c| !ident(c)) {
        if word.starts_with("dk_glyph_") {
            names.insert(word.to_string());
        }
    }
}

#[cfg(test)]
mod tests;
