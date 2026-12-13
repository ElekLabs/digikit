//! Embeds the files of `sdk/decl/` so that `Decl::embedded` carries the contract the crate was built with (browser build, tests). The list is written to
//! `$OUT_DIR/sdk_decl_files.rs`; a new file needs no change here.

use std::fmt::Write;
use std::path::PathBuf;

fn walk(dir: &std::path::Path, rel: &str, out: &mut Vec<(String, PathBuf)>) {
    println!("cargo:rerun-if-changed={}", dir.display());
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let rel = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        let p = e.path();
        if p.is_dir() {
            walk(&p, &rel, out);
        } else if name.ends_with(".toml") {
            println!("cargo:rerun-if-changed={}", p.display());
            out.push((rel, p));
        }
    }
}

fn main() {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../sdk/decl");
    let mut files = vec![];
    walk(&dir, "", &mut files);
    files.sort();
    let mut s = String::from("const EMBEDDED: &[(&str, &str)] = &[\n");
    // The text itself goes into the generated source: an include path, absolute or built from
    // CARGO_MANIFEST_DIR, would make the crate's cache key differ per worktree.
    for (rel, p) in &files {
        let text =
            std::fs::read_to_string(p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
        let _ = writeln!(s, "    ({rel:?}, {text:?}),");
    }
    s.push_str("];\n");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("sdk_decl_files.rs");
    std::fs::write(out, s).unwrap();
}
