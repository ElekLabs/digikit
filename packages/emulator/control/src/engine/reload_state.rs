//! What a `dev.reload` swap leaves behind.

/// The image now running is the baseline with module code written over it, and the boot cache holds the baseline's ready state, not
/// the running image's.
pub(crate) struct ReloadState {
    /// SHA-256 of the image running after the last `dev.reload`. The state is valid while `Loaded::current` still is that image.
    pub(crate) running_sha: String,
    /// The image whose ready pair is in the boot cache: the last image that was booted or restored from it.
    pub(crate) baseline: Vec<u8>,
}
