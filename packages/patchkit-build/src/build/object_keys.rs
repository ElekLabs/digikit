//! The key of a core object, computed from its sources now: what the objects store takes before it looks at any sidecar.
//!
//! The one owner of "module to key" on the build side: it finds the module of an object file, hashes its sources the way the builders do
//! (`source_hash`, no compile) and returns that. A hash that cannot be computed here (the ColdFire preprocessor is missing) is `None`: the
//! store then takes the index of the merge base or refuses; it never trusts a sidecar the sources have not vouched for.
use super::*;
use crate::keys::Keys;
use std::cell::RefCell;
use std::collections::BTreeMap;

/// Computes keys for the objects of the repository around them, once per object and process.
#[derive(Default)]
pub struct BuildKeys {
    memo: RefCell<BTreeMap<PathBuf, Option<String>>>,
}

impl BuildKeys {
    pub fn new() -> BuildKeys {
        BuildKeys::default()
    }
}

/// The module directory and the repository root that hold `object`.
fn locate(object: &Path) -> Option<(PathBuf, PathBuf)> {
    let file = object
        .parent()?
        .canonicalize()
        .ok()?
        .join(object.file_name()?);
    let moddir = file
        .ancestors()
        .skip(1)
        .find(|d| d.join("module.toml").is_file())?
        .to_path_buf();
    let root = moddir
        .ancestors()
        .find(|d| d.join("mise.toml").is_file())?
        .to_path_buf();
    Some((root, moddir))
}

impl Keys for BuildKeys {
    fn computed(&self, object: &Path) -> Option<String> {
        if let Some(k) = self.memo.borrow().get(object) {
            return k.clone();
        }
        let key = (|| {
            let (root, moddir) = locate(object)?;
            let file = object
                .parent()?
                .canonicalize()
                .ok()?
                .join(object.file_name()?);
            let rel = file
                .strip_prefix(&moddir)
                .ok()?
                .to_string_lossy()
                .replace('\\', "/");
            let env = Env::new(&root);
            let m = manifest(&moddir).ok()?;
            let header = m.workbench_header(&env.root, &moddir).ok()?;
            let o = m.built().find(|o| o.path == rel && !o.sources.is_empty())?;
            source_hash(&env, &moddir, o, &m, header.as_ref()).ok()
        })();
        self.memo
            .borrow_mut()
            .insert(object.to_path_buf(), key.clone());
        key
    }
}
