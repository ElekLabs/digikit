// The identity of the host-side DSP engine: the SHA-256 of the sources that decide, besides the core library's own identity,
// what the DSP computes (the engine and its models, the runtime, the fast tier and the glue of this crate). `src/dsp_init.rs`
// puts it in the key of a stored initialised DSP state, so an engine change never reuses a state the old engine made.
#[path = "../sharc-rt/src/sha256.rs"]
mod sha256;

use std::path::{Path, PathBuf};

/// Directories and files, relative to this crate.
const SOURCES: &[&str] = &[
    "src",
    "build.rs",
    "Cargo.toml",
    "../sharc/src",
    "../sharc/build.rs",
    "../sharc/Cargo.toml",
    "../sharc-rt/src",
    "../sharc-rt/build.rs",
    "../sharc-rt/Cargo.toml",
    "../sharc-fast-cl/src",
    "../sharc-fast-cl/Cargo.toml",
    // the seed tables `sharc`'s build script generates into the engine
    "../../../tools/sharc_dev/sharc_core/seed_tables.py",
];

fn files(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_dir() {
        for entry in std::fs::read_dir(path).expect("read source dir") {
            files(&entry.expect("dir entry").path(), out);
        }
    } else if path.extension().is_some_and(|e| e != "swp") {
        out.push(path.to_path_buf());
    }
}

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let mut hash = sha256::Sha256::new();
    for source in SOURCES {
        let path = root.join(source);
        println!("cargo:rerun-if-changed={}", path.display());
        let mut list = Vec::new();
        files(&path, &mut list);
        list.sort();
        assert!(!list.is_empty(), "no engine source at {}", path.display());
        for file in list {
            let rel = file.strip_prefix(&root).expect("under the manifest dir");
            hash.update(rel.to_string_lossy().replace('\\', "/").as_bytes());
            hash.update(&[0]);
            hash.update(&std::fs::read(&file).expect("read source"));
            hash.update(&[0]);
        }
    }
    hash.update(std::env::var("TARGET").expect("target").as_bytes());
    let hex: String = hash.finish().iter().map(|b| format!("{b:02x}")).collect();
    println!("cargo:rustc-env=SHARC_PEER_ENGINE_SHA256={hex}");
}
