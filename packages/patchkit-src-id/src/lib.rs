//! A hash of the sources `patchkit` is built from (build.rs): a cache of patched images keys on it. A crate of its own, so the
//! patchkit library never depends on the hash: an edit to a path dependency of patchkit reruns this build script only. [`source_id`] is
//! the rule, for another crate's build script.

mod tree;

pub use tree::source_id;

pub const SRC_ID: &str = env!("PATCHKIT_SRC_ID");
