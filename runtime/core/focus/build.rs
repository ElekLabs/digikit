// Compiles tests/c/*.c against sdk/include into a static library that tests/c_seam.rs links.
use std::path::PathBuf;

fn main() {
    // the C test links into host test binaries only: a cross build of the package (ColdFire) compiles nothing here
    if std::env::var("TARGET") != std::env::var("HOST") {
        return;
    }
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let sdk = root.join("../../../sdk/include");
    let src = root.join("tests/c");
    println!("cargo:rerun-if-changed={}", sdk.display());
    println!("cargo:rerun-if-changed={}", src.display());
    // the chooser view of the system package is tested here over the real glue (tests/c/chooser_view.c includes it)
    let part = root.join("../../apps/ui-components");
    println!("cargo:rerun-if-changed={}", part.display());
    let mut sources: Vec<PathBuf> = std::fs::read_dir(&src)
        .expect("tests/c")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "c"))
        .collect();
    sources.sort();
    cc::Build::new()
        .std("c11")
        .warnings(false)
        .flag("-Wall")
        .flag("-Wextra")
        .flag("-Werror")
        .include(&sdk)
        .include(part.join("src"))
        .include(part.join("focus"))
        .files(&sources)
        .compile("dkrt_focus_c");
}
