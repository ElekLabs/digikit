//! `patchkit build --check-hash`: is each committed core object's sidecar current for the sources, judged by the source hash alone?
//!
//! The full stale check (`build --check`) rebuilds every object and needs the ColdFire toolchains. The hash of a SHARC+ or a Rust object
//! is computed from files (the sources, the Cargo path dependencies, the toolchain pins), so those are compared with the committed
//! sidecar's `source_sha256` without a compiler. A ColdFire C or assembly object's hash also reads the compiler's dependency list and its
//! version, so it is reported as skipped here and stays with `build --check`.

use super::*;

/// What the comparison of one object finds.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Current,
    /// The sidecar names another hash than the sources give now.
    Stale {
        want: String,
        have: String,
    },
    /// The sidecar is missing or has no `source_sha256`.
    NoSidecar {
        want: String,
    },
}

/// The decision: the hash of the sources now against the text of the committed sidecar.
pub fn verdict(want: &str, sidecar: Option<&str>) -> Verdict {
    let have = sidecar
        .and_then(|t| serde_json::from_str::<Value>(t).ok())
        .and_then(|v| v.get("source_sha256")?.as_str().map(str::to_string));
    match have {
        None => Verdict::NoSidecar { want: want.into() },
        Some(h) if h == want => Verdict::Current,
        Some(have) => Verdict::Stale {
            want: want.into(),
            have,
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

/// Every object of the core module in `moddir` that lists sources. A content module has no committed objects: it yields nothing.
pub fn check_module(root: &Path, moddir: &Path) -> Result<Vec<Checked>> {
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
                let side = provenance_path(&moddir.join(&o.path))
                    .and_then(|p| std::fs::read_to_string(p).ok());
                Some(verdict(&want, side.as_deref()))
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
