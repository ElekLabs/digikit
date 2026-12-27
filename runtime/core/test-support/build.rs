//! With the `canvas-driver` feature, builds the C driver of the canvas contract (sdk/tests/canvas/sub_driver.c) that `canvas_driver` declares.
//! With the `shortcut-queries` feature, builds the Workbench query handlers of digikit/shortcut-manager and their driver for the host; the assembly test of the runtime
//! declares and runs the driver, and gives the calls of the shortcuts service and the binding list that the handlers make.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "canvas-driver")]
    {
        let root = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
        let sdk = root.join("../../../sdk");
        println!(
            "cargo:rerun-if-changed={}",
            sdk.join("tests/canvas").display()
        );
        println!("cargo:rerun-if-changed={}", sdk.join("include").display());
        cc::Build::new()
            .std("c11")
            .warnings(false)
            .flag("-Wall")
            .flag("-Wextra")
            .flag("-Werror")
            .include(sdk.join("include"))
            .file(sdk.join("tests/canvas/sub_driver.c"))
            .file(root.join("../../apps/ui-components/src/sub_canvas.c"))
            .compile("dk_canvas_driver");
    }
    #[cfg(feature = "shortcut-queries")]
    {
        let root = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
        let include = root.join("../../../sdk/include");
        let module = root.join("../../../modules/tool/digikit/shortcut-manager");
        for dir in ["src/c", "tests", "workbench/gen"] {
            println!("cargo:rerun-if-changed={}", module.join(dir).display());
        }
        println!("cargo:rerun-if-changed={}", include.display());
        cc::Build::new()
            .std("c11")
            .warnings(false)
            .flag("-Wall")
            .flag("-Wextra")
            .flag("-Werror")
            .flag("-Wno-unknown-pragmas")
            .include(include)
            .include(module.join("workbench/gen"))
            .include(module.join("src/c"))
            .file(module.join("src/c/shortcut_queries.c"))
            .file(module.join("src/c/shortcut_query.c"))
            .file(module.join("src/c/save_refusal.c"))
            .file(module.join("src/c/key_text.c"))
            .file(module.join("tests/queries-seam.c"))
            .compile("dk_shortcut_queries");
    }
}
