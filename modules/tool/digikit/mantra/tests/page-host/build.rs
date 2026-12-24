// Compiles the page's C, the components the system package serves to it and the driver ../page-driver.c into a static library that tests/page.rs links.
use std::path::{Path, PathBuf};

/// The module's sources the page reaches. The generators are the driver's own made-up table.
const PAGE: [&str; 10] = [
    "mantra_page",
    "mantra_cells",
    "mantra_steps",
    "page_title",
    "mantra",
    "driven_track",
    "generators",
    "name_hash",
    "track_value",
    "track_settings",
];
const COMPONENTS: [&str; 5] = ["param_row", "title_bar", "page_dots", "sub_canvas", "text"];

fn main() {
    // the test links into host test binaries only
    if std::env::var("TARGET") != std::env::var("HOST") {
        return;
    }
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let module = here.join("../..");
    let root = module.join("../../../..");
    let sdk = root.join("sdk/include");
    let components = root.join("runtime/apps/ui-components/src");
    for dir in [
        &sdk,
        &components,
        &module.join("src/c"),
        &module.join("tests"),
        &module.join("generators"),
        &module.join("workbench/gen"),
    ] {
        println!("cargo:rerun-if-changed={}", dir.display());
    }
    let c = |dir: &Path, name: &str| dir.join(format!("{name}.c"));
    cc::Build::new()
        .std("c11")
        .warnings(false)
        // a 64-bit host's `Focus` is larger than the words the generated header reserves for the 32-bit targets: give `dk_focus` room for it
        .define("DK_UI_GEN_FOCUS_WORDS_H", None)
        .define("DK_FOCUS_WORDS", "256")
        .flag("-Wall")
        .flag("-Wextra")
        .flag("-Werror")
        .include(&sdk)
        .include(module.join("generators"))
        .include(module.join("workbench/gen"))
        .include(module.join("tests/stubs"))
        .file(module.join("tests/page-driver.c"))
        .files(PAGE.map(|n| c(&module.join("src/c"), n)))
        .files(COMPONENTS.map(|n| c(&components, n)))
        .compile("mantra_page_c");
}
