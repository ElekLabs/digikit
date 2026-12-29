//! Embeds the device files (`devices/*.toml`) so that the device list is data: a new device file is one more entry here after a
//! rebuild, with no change to the Rust sources. The file list is written to `$OUT_DIR/device_files.rs` (see `src/devdata.rs`).
//! The files are embedded whole, `[[firmware]]` tables included: the web app ships device files with their stock-image hashes to
//! identify the firmware a user selects, so the browser build may carry them. The patch anchors (`ports/`) are not embedded;
//! they come at run time (`apps/web/tests/patchkit.wasm.test.ts`).

use std::fmt::Write;
use std::path::PathBuf;

fn main() {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../devices");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(".toml"))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    let mut s = String::from("pub const DEVICE_FILES: &[(&str, &str)] = &[\n");
    for n in &names {
        let p = dir.join(n);
        // The text itself goes into the generated source: an include path, absolute or built from
        // CARGO_MANIFEST_DIR, would make the crate's cache key differ per worktree.
        let text =
            std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
        println!("cargo:rerun-if-changed={}", p.display());
        let _ = writeln!(s, "    ({n:?}, {text:?}),");
    }
    s.push_str("];\n");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    std::fs::write(out.join("device_files.rs"), s).unwrap();
    // the interrupt sources of card code and who may take them (`src/interrupt_source.rs`): a declaration, no patch anchor
    let p = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("../../ports/fw/interrupt.toml");
    println!("cargo:rerun-if-changed={}", p.display());
    let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
    std::fs::write(out.join("interrupt_file.rs"), format!("{text:?}")).unwrap();
}
