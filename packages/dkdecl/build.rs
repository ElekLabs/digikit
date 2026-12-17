//! Embeds the files of `sdk/decl/` so that `Decl::embedded` carries the contract the crate was built with (browser build, tests). The list is written to
//! `$OUT_DIR/sdk_decl_files.rs`; a new file needs no change here.

use std::fmt::Write;
use std::path::PathBuf;

fn walk(dir: &std::path::Path, rel: &str, exts: &[&str], out: &mut Vec<(String, PathBuf)>) {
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
            walk(&p, &rel, exts, out);
        } else if exts.iter().any(|e| name.ends_with(e)) {
            println!("cargo:rerun-if-changed={}", p.display());
            out.push((rel, p));
        }
    }
}

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../sdk");
    let mut s = String::new();
    // The text itself goes into the generated source: an include path, absolute or built from
    // CARGO_MANIFEST_DIR, would make the crate's cache key differ per worktree.
    for (name, dir, exts) in [
        ("EMBEDDED", "decl", &[".toml"][..]),
        ("EMBEDDED_PROTO", "proto", &[".proto", ".baseline"][..]),
    ] {
        let mut files = vec![];
        walk(&root.join(dir), "", exts, &mut files);
        files.sort();
        let _ = writeln!(s, "const {name}: &[(&str, &str)] = &[");
        for (rel, p) in &files {
            let text =
                std::fs::read_to_string(p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
            let _ = writeln!(s, "    ({rel:?}, {text:?}),");
        }
        s.push_str("];\n");
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("sdk_decl_files.rs");
    std::fs::write(out, s).unwrap();
}
