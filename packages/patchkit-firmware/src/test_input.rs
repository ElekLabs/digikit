//! What a test reads besides the repository's own files: the stock images, found by one folder rule, and the built tools. A test
//! that lacks one says so through [`skip`]. With `DIGI_REQUIRE_INPUTS=1`, as the cached test targets set it, that is a failure, so
//! no run with a skipped test is stored as a pass.

use std::path::{Path, PathBuf};

use crate::devdata;
use crate::error::sha256_hex;
use crate::port::Registry;

/// Says that a test cannot run because `what` is missing, or panics when the inputs are required.
pub fn skip(what: &str) {
    assert!(
        std::env::var("DIGI_REQUIRE_INPUTS").as_deref() != Ok("1"),
        "missing test input: {what}"
    );
    eprintln!("SKIP: missing {what}");
}

/// The folder of the stock images: `$DIGI_FIRMWARE_DIR` (relative to the repository `root`), else `firmware/`.
pub fn firmware_dir(root: &Path) -> PathBuf {
    match std::env::var_os("DIGI_FIRMWARE_DIR").filter(|dir| !dir.is_empty()) {
        Some(dir) => root.join(dir),
        None => root.join("firmware"),
    }
}

/// The stock image of this file name; `None` is a skip.
pub fn stock_image(root: &Path, name: &str) -> Option<Vec<u8>> {
    let path = firmware_dir(root).join(name);
    let bytes = std::fs::read(&path).ok();
    if bytes.is_none() {
        skip(&format!("the stock image {}", path.display()));
    }
    bytes
}

/// The `.syx` files of the stock image folder, sorted.
pub fn stock_image_paths(root: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(firmware_dir(root))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|x| x == "syx"))
        .collect();
    paths.sort();
    paths
}

/// The stock image with this sha256, whatever its file name; `None` is a skip.
pub fn stock_image_by_sha(root: &Path, sha: &str) -> Option<Vec<u8>> {
    let found = stock_image_paths(root)
        .into_iter()
        .filter_map(|path| std::fs::read(path).ok())
        .find(|bytes| sha256_hex(bytes) == sha);
    if found.is_none() {
        skip(&format!("the stock image with sha256 {sha}"));
    }
    found
}

/// The image of the device's acceptance firmware (`[acceptance] firmware`, the hash from its port); `None` for a device without
/// an acceptance cell, and a skip when the image is not there.
pub fn acceptance_image(root: &Path, registry: &Registry, short: &str) -> Option<Vec<u8>> {
    let device = devdata::all().iter().find(|d| d.short == short)?;
    let version = &device.identity.acceptance.as_ref()?.firmware;
    let id = format!("{short}-{version}");
    let port = registry
        .by_id(&id)
        .unwrap_or_else(|| panic!("no port {id}"));
    stock_image_by_sha(root, &port.port.syx_sha256)
}
