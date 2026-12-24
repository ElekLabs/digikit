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
    let file = patchkit_object::keys::resolve(object)?;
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
            let file = patchkit_object::keys::resolve(object)?;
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

/// The hash of the sources of each built object of the core module in `moddir` now: (repository-relative object path, hash). None where it
/// cannot be computed here (the ColdFire preprocessor is missing). A content module has no committed objects: it yields nothing.
pub fn module_keys(root: &Path, moddir: &Path) -> Result<Vec<(String, Option<String>)>> {
    let env = Env::new(root);
    let m = manifest(moddir)?;
    if m.is_content() {
        return Ok(vec![]);
    }
    let header = m.workbench_header(&env.root, moddir)?;
    let canon = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let (root, moddir) = (canon(root), canon(moddir));
    Ok(m.built()
        .filter(|o| !o.sources.is_empty())
        .map(|o| {
            let rel = moddir
                .join(&o.path)
                .strip_prefix(&root)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            (rel, source_hash(&env, &moddir, o, &m, header.as_ref()).ok())
        })
        .collect())
}

/// Every core object of the repository at `root`: the repository-relative path of each built object with sources of each module under
/// `runtime/` and `services/` that is not a content module (the `[[object]]` list and the system package, package part and shared package
/// objects). The module manifests own this list; it does not depend on what is built or published.
pub fn core_objects(root: &Path) -> Result<Vec<String>> {
    let mut out = vec![];
    for tree in ["runtime", "services"] {
        for moddir in all_modules(root, Some(&root.join(tree))) {
            let m = manifest(&moddir)?;
            if m.is_content() {
                continue;
            }
            let rel = moddir.strip_prefix(root).unwrap_or(&moddir);
            for o in m.built().filter(|o| !o.sources.is_empty()) {
                let mut parts: Vec<String> = vec![];
                for c in rel.join(&o.path).components() {
                    match c {
                        std::path::Component::ParentDir => {
                            parts.pop();
                        }
                        std::path::Component::CurDir => {}
                        c => parts.push(c.as_os_str().to_string_lossy().into_owned()),
                    }
                }
                let path = parts.join("/");
                // the inventory of `tools/nx/tracked-objects.mjs`: an object file in a `build/` folder
                if path.ends_with(".dko.json")
                    && Path::new(&path)
                        .parent()
                        .is_some_and(|d| d.ends_with("build"))
                {
                    out.push(path);
                }
            }
        }
    }
    out.sort();
    Ok(out)
}

#[cfg(test)]
mod tests;
