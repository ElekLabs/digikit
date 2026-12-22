//! `patchkit build --check-hash`: what the sources of each core object hash to now, against the index of the merge base with main?
//!
//! The full stale check (`build --check`) rebuilds every object and needs the ColdFire toolchains. The hash of a SHARC+ or a Rust object
//! is computed from files (the sources, the Cargo path dependencies, the toolchain pins), so those are compared with the `source_sha256`
//! the index of the merge base names, without a compiler. A ColdFire C or assembly object's hash also reads the compiler's dependency list
//! and its version, so it is reported as skipped here and stays with `build --check`.

use super::*;

/// What the comparison of one object finds.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Current,
    /// The index names another hash than the sources give now: the change of this branch, which CI builds.
    Stale {
        want: String,
        have: String,
    },
    /// The index has no entry for the object (a new object).
    NoSidecar {
        want: String,
    },
}

/// The decision: the hash of the sources now against the `source_sha256` the base index names.
pub fn verdict(want: &str, indexed: Option<&str>) -> Verdict {
    match indexed {
        None => Verdict::NoSidecar { want: want.into() },
        Some(h) if h == want => Verdict::Current,
        Some(have) => Verdict::Stale {
            want: want.into(),
            have: have.into(),
        },
    }
}

/// One object of a core module and what was found.
#[derive(Debug, PartialEq, Eq)]
pub struct Checked {
    /// The object's path in its module.
    pub path: String,
    /// `None`: not judged here (a ColdFire C or assembly object).
    pub verdict: Option<Verdict>,
}

/// Every object of the core module in `moddir` that lists sources, judged against `base` (object path to `source_sha256` in the index of the merge base). A content module
/// has no committed objects: it yields nothing.
pub fn check_module(
    root: &Path,
    moddir: &Path,
    base: &std::collections::BTreeMap<String, String>,
) -> Result<Vec<Checked>> {
    let env = Env::new(root);
    let m = manifest(moddir)?;
    if m.is_content() {
        return Ok(vec![]);
    }
    let header = m.workbench_header(&env.root, moddir)?;
    m.built()
        .filter(|o| !o.sources.is_empty())
        .map(|o| {
            let verdict = if matches!(kind_of(&o.sources), Kind::Cf | Kind::Shared) {
                None
            } else {
                let want = source_hash(&env, moddir, o, &m, header.as_ref())?;
                let canon = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
                let rel = canon(moddir)
                    .join(&o.path)
                    .strip_prefix(canon(root))
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_default();
                Some(verdict(&want, base.get(&rel).map(String::as_str)))
            };
            Ok(Checked {
                path: o.path.clone(),
                verdict,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
