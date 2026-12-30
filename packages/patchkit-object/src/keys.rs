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

/// The absolute path of `object` with symlinks and `..` resolved in its folders, whether or not the file or its `build/` folder exists
/// yet: the deepest existing ancestor of the folder is canonicalised, the rest is joined. The file itself is not followed, so an object
/// that is a link keeps its place in the repository. An object not built yet (a part of a package, before its build) has the same key
/// path as the built one.
pub fn resolve(object: &Path) -> Option<std::path::PathBuf> {
    use std::path::{Component, PathBuf};
    let abs = std::path::absolute(object).ok()?;
    let name = abs.file_name()?.to_owned();
    // a `..` is applied to the real folder before it (a link in front of it counts), when that folder exists
    let mut dir = PathBuf::new();
    for c in abs.parent()?.components() {
        match c {
            Component::ParentDir => {
                dir = dir.canonicalize().unwrap_or(dir);
                dir.pop();
            }
            Component::CurDir => {}
            c => dir.push(c),
        }
    }
    let mut tail = vec![];
    let mut head = dir.as_path();
    loop {
        if let Ok(canon) = head.canonicalize() {
            return Some(tail.iter().rev().fold(canon, |p, n| p.join(n)).join(name));
        }
        tail.push(head.file_name()?.to_owned());
        head = head.parent()?;
    }
}

#[cfg(test)]
mod tests;
