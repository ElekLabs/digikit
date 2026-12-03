//! `dev.reload`: the ready state it restores before it writes module code.

use super::*;

/// What the controller knows about the firmware it is running.
/// What a swap leaves behind: the image now running is the baseline with module code written over it, and the boot cache holds the
/// baseline's ready state, not the running image's.
pub(super) struct ReloadState {
    /// SHA-256 of the image running after the last `dev.reload`. The state is valid while `Loaded::current` still is that image.
    pub(super) running_sha: String,
    /// The image whose ready pair is in the boot cache: the last image that was booted or restored from it.
    pub(super) baseline: Vec<u8>,
}

/// A `dev.reload` reply with the build report of `build: true` added.
pub(super) fn with_build(mut reply: Value, build: &Option<Value>) -> Value {
    if let Some(b) = build {
        reply["build"] = b.clone();
    }
    reply
}

/// The modules `dev.reload` swaps without a boot, besides every module that requires `core/ui`.
pub(super) const SWAP_DEFAULT: &[&str] = &["core/ui", "core/digikit-menu"];
