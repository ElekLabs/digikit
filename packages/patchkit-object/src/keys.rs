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

/// The absolute path of `object` with symlinks and `..` resolved, whether or not the file or its `build/` folder exists yet: the deepest
/// existing ancestor is canonicalised, the rest is joined lexically. An object not built yet (a part of a package, before its build)
/// has the same key path as the built one.
pub fn resolve(object: &Path) -> Option<std::path::PathBuf> {
    use std::path::Component;
    let abs = std::path::absolute(object).ok()?;
    let mut lexical = std::path::PathBuf::new();
    for c in abs.components() {
        match c {
            Component::ParentDir => {
                lexical.pop();
            }
            Component::CurDir => {}
            c => lexical.push(c),
        }
    }
    let mut tail = vec![];
    let mut head = lexical.as_path();
    loop {
        if let Ok(canon) = head.canonicalize() {
            return Some(tail.iter().rev().fold(canon, |p, n| p.join(n)));
        }
        tail.push(head.file_name()?.to_owned());
        head = head.parent()?;
    }
}

#[cfg(test)]
mod tests {
    use super::resolve;

    #[test]
    fn an_unbuilt_object_resolves_through_dotdot() {
        let t = std::env::temp_dir().join(format!("pk-resolve-{}", std::process::id()));
        std::fs::create_dir_all(t.join("a")).unwrap();
        std::fs::create_dir_all(t.join("b")).unwrap();
        let canon = t.canonicalize().unwrap();
        let got = resolve(&t.join("a/../b/build/x.dko.json")).unwrap();
        assert_eq!(got, canon.join("b/build/x.dko.json"));
        std::fs::remove_dir_all(&t).unwrap();
    }
}
