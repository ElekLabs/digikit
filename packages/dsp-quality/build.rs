//! `DSP_QUALITY_SRC_ID`: the sources of the measuring tool (this crate with its expectations, and what it links, the SDK's
//! runtime version among it). A stored result made with another one is outdated.

use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    println!(
        "cargo:rustc-env=DSP_QUALITY_SRC_ID={}",
        patchkit_src_id::source_id(&manifest, &manifest)
    );
}
