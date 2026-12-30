//! Hashes the sources patchkit is built from into `PATCHKIT_SRC_ID`. It lives in a crate of its own so that the large patchkit
//! library does not depend on it: an edit to a path dependency reruns only this small build script, never the patchkit compile.

include!("src/tree.rs");

/// `PATCHKIT_SRC_ID`: a cache of patched images keys on it (`patchkit_src_id::SRC_ID`), so a change to the linker, the apply
/// code or a crate that parses or sizes what it packs never serves an image made before it.
fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("../patchkit-apply")
        .canonicalize()
        .expect("packages/patchkit-apply");
    println!(
        "cargo:rustc-env=PATCHKIT_SRC_ID={}",
        source_id(&manifest, &manifest.join("src"))
    );
}
