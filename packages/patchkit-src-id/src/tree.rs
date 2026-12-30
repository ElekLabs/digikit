// The hash of the sources a crate is built from, for a build script: patchkit-src-id's own includes this file, others call it
// as a build dependency. One rule for every such stamp.

use std::path::{Path, PathBuf};

/// The rule of the unit-test sources, `config/test-source-patterns.json` (the one `src/build/test_source.rs` reads for the object source
/// hash): the names of its two lists. The file is two flat arrays of strings, read here without a JSON crate.
struct TestSources {
    dirs: Vec<String>,
    rust_files: Vec<String>,
}

impl TestSources {
    fn read(manifest: &Path) -> TestSources {
        let file = manifest.join("../../config/test-source-patterns.json");
        println!("cargo:rerun-if-changed={}", file.display());
        let text = std::fs::read_to_string(&file).expect("config/test-source-patterns.json");
        let list = |key: &str| -> Vec<String> {
            let at = text.find(&format!("\"{key}\"")).expect(key);
            let open = at + text[at..].find('[').expect(key);
            let close = open + text[open..].find(']').expect(key);
            text[open + 1..close]
                .split('"')
                .skip(1)
                .step_by(2)
                .map(str::to_string)
                .collect()
        };
        TestSources {
            dirs: list("dirs"),
            rust_files: list("rust_files"),
        }
    }

    fn is_test_dir(&self, name: &str) -> bool {
        self.dirs.iter().any(|d| d == name)
    }

    /// A Rust file by its own name; a pattern has at most one `*`.
    fn is_test_file(&self, name: &str) -> bool {
        name.ends_with(".rs")
            && self.rust_files.iter().any(|p| match p.split_once('*') {
                None => p == name,
                Some((head, tail)) => {
                    name.len() >= head.len() + tail.len()
                        && name.starts_with(head)
                        && name.ends_with(tail)
                }
            })
    }
}

/// A hash (FNV-1a over the files in name order) of `own`, a folder of the crate in `manifest`, and of every workspace crate that
/// the crate links through `path` dependencies, transitively (read from the Cargo.toml files, not listed here). Files that no code
/// is built from stay out, as they stay out of the Nx build inputs (`tools/nx/not-build-inputs.mjs`): Markdown, the Nx
/// `project.json`, and the unit-test sources of the rule (test directories, `tests.rs`, `*_tests.rs`, ...). It tells cargo to
/// run the build script again when one of them changes.
pub fn source_id(manifest: &Path, own: &Path) -> String {
    let rule = TestSources::read(manifest);
    let mut roots = vec![own.to_path_buf()];
    let mut seen = vec![manifest.to_path_buf()];
    let mut todo = vec![manifest.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for dep in path_dependencies(&dir) {
            if !seen.contains(&dep) {
                seen.push(dep.clone());
                roots.push(dep.clone());
                todo.push(dep);
            }
        }
    }
    let mut files = vec![];
    let mut dirs = roots;
    while let Some(d) = dirs.pop() {
        println!("cargo:rerun-if-changed={}", d.display());
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            let name = e.file_name();
            if p.is_dir() {
                let name = name.to_string_lossy();
                if !matches!(&*name, "target" | "examples" | "benches") && !rule.is_test_dir(&name)
                {
                    dirs.push(p);
                }
            } else {
                let name = name.to_string_lossy();
                if name.ends_with(".md") || name == "project.json" || rule.is_test_file(&name) {
                    continue;
                }
                println!("cargo:rerun-if-changed={}", p.display());
                files.push(p);
            }
        }
    }
    files.sort();
    let mut h: u64 = 0xcbf29ce484222325;
    for f in files {
        for b in std::fs::read(&f).unwrap_or_default() {
            h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
        }
    }
    format!("{h:016x}")
}

/// The `path = "..."` dependencies (normal, build and target tables, not dev-dependencies) of the crate in `dir`, as canonical directories.
fn path_dependencies(dir: &Path) -> Vec<PathBuf> {
    let toml = dir.join("Cargo.toml");
    println!("cargo:rerun-if-changed={}", toml.display());
    let text = std::fs::read_to_string(&toml).unwrap_or_default();
    let mut live = false;
    let mut out = vec![];
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            live = t.contains("dependencies") && !t.contains("dev-dependencies");
        } else if live
            && !t.contains("optional = true")
            && let Some(at) = t.find("path = \"")
        {
            let rest = &t[at + 8..];
            if let Some(end) = rest.find('"')
                && let Ok(p) = dir.join(&rest[..end]).canonicalize()
            {
                out.push(p);
            }
        }
    }
    out
}
