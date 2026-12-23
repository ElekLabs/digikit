//! With the `canvas-driver` feature, builds the C driver of the canvas contract (sdk/tests/canvas/sub_driver.c) that `canvas_driver` declares.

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
}
