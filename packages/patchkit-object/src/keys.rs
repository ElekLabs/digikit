//! Where the key of a core object can be computed: the builder that knows the module, passed in by the caller.
use std::path::Path;

/// The `source_sha256` an object has for the sources in the tree now, when the caller can compute it (the toolchain is present).
/// `None`: it cannot be computed here, so the store takes the key from the index of the merge base, or refuses.
pub trait Keys {
    fn computed(&self, object: &Path) -> Option<String>;
}

/// No builder: the readers that cannot compute a key (the store alone).
pub struct NoKeys;

impl Keys for NoKeys {
    fn computed(&self, _object: &Path) -> Option<String> {
        None
    }
}
