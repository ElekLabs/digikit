// Compiles tests/c/menu_fake.c, which includes the menu's own sources. The components and SDK sources the menu calls are linked
// by dkui-host, the fake of <dk/platform/ui.h>.
use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let includes = [
        root.join("../../../../../sdk/include"),
        root.join("../../../../core/include"),
        root.join("../../../../platform/ui/include"),
        root.join("../../../ui-components/src"),
        // the fake's stand-in headers (dk_glyphs.h)
        root.join("../../../../platform/ui/host/tests/c"),
    ];
    let fake = root.join("tests/c/menu_fake.c");
    for path in includes.iter().chain([&root.join("../../src"), &fake]) {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    cc::Build::new()
        .std("c11")
        .warnings(false)
        .flag("-Wall")
        .flag("-Wextra")
        .flag("-Werror")
        .opt_level(1)
        .includes(&includes)
        .file(&fake)
        .compile("dkmenuhost");
}
