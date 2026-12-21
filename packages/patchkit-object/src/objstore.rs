//! The objects store: where the bytes of a core object come from.
//!
//! Objects (`x.dko.json`) are large and change on every source edit, so they are not committed, and neither are their sidecars
//! (`x.dko.prov.json`, which name the `source_sha256` the object was built from): both are build output. The store keeps objects under that
//! hash on an append-only git branch (`objects`) at `objects/<source_sha256>/<file name>`, beside the sidecar of the same build, and one
//! index per main commit (`objects/index/<commit>.json`, see [`index`]). A reader takes the hash from the sidecar a local build wrote or,
//! without one, from the index of the merge base with `origin/main`, looks in the local cache (`out/cache/objects/<hash>/`), then on the
//! branch, checks what it got, and makes the object file in the tree equal to it. An object the branch does not hold is a local build that
//! is not published yet: the file in the tree stands.
//!
//! `DIGI_OBJECT_REMOTE` names the remote (default `origin`); the branch is `objects`.
//!
//! This module is the one owner of "where an object comes from"; [`publish`] adds objects to the branch.
use crate::dko::{Dko, Provenance, names_path, provenance_path};
use crate::error::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

pub mod index;
pub mod publish;

use crate::keys::{Keys, NoKeys};

/// The environment variable that names the remote of the `objects` branch.
pub const REMOTE_VAR: &str = "DIGI_OBJECT_REMOTE";
/// `off` makes `for_dir` find no store: every object is what its sources build here (the CI build, which proves what the sources produce).
pub const STORE_VAR: &str = "DIGI_OBJECT_STORE";
/// The branch that holds the objects.
pub const BRANCH: &str = "objects";
/// The folder of the branch (and of the cache) that holds one folder per source hash.
pub const FOLDER: &str = "objects";

#[derive(Debug)]
pub struct Store {
    /// The working tree of the repository.
    top: PathBuf,
    remote: String,
}

/// The path of an object on the branch.
pub fn branch_path(hash: &str, file_name: &str) -> String {
    format!("{FOLDER}/{hash}/{file_name}")
}

pub(crate) fn git(top: &Path, args: &[&str]) -> Result<std::process::Output> {
    Command::new("git")
        .arg("-C")
        .arg(top)
        .args(args)
        .output()
        .map_err(|e| err!("git {}: {e}", args.join(" ")))
}

impl Store {
    /// The store of the repository holding `dir`, when `dir` is in a repository.
    pub fn for_dir(dir: &Path) -> Option<Store> {
        if std::env::var(STORE_VAR).is_ok_and(|v| v == "off") {
            return None;
        }
        let remote = std::env::var(REMOTE_VAR).unwrap_or_else(|_| "origin".into());
        Store::open(dir, &remote)
    }

    /// The store of the repository holding `dir`, reading the branch of `remote`.
    pub fn open(dir: &Path, remote: &str) -> Option<Store> {
        let out = git(dir, &["rev-parse", "--show-toplevel"]).ok()?;
        out.status.success().then(|| Store {
            top: PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()),
            remote: remote.into(),
        })
    }

    fn cache_file(&self, hash: &str, name: &str) -> PathBuf {
        self.top.join("out/cache").join(branch_path(hash, name))
    }

    fn tracking_ref(&self) -> String {
        format!("refs/remotes/{}/{BRANCH}", self.remote)
    }

    /// The text of the object file `object`, which a committed sidecar names. The store's copy of the build the sidecar names wins: the file
    /// is written when it is missing or differs (a pull that changed the sidecar leaves an old file behind). An object the store does not
    /// hold is an unpublished local build: its file stands. Fails when there is no sidecar, or the store does not hold the object and the
    /// file is missing; or the store's object is not the build the sidecar names, or does not parse.
    pub fn object_text(&self, object: &Path) -> Result<String> {
        self.object_text_with(object, &NoKeys)
    }

    /// [`Store::object_text`] with a builder that can compute the key of a core object (see [`Store::key_of`]).
    pub fn object_text_with(&self, object: &Path, keys: &dyn Keys) -> Result<String> {
        let name = object
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| err!("{}: not an object file", object.display()))?;
        let want = self.key_of(object, keys)?;
        let local = std::fs::read_to_string(object).ok();
        let cached = self.cache_file(&want, name);
        let stored = match std::fs::read_to_string(&cached) {
            Ok(t) if check(&t, &want, object).is_ok() => Some(t),
            _ => self.fetch(object, name, &want, &cached)?,
        };
        match (stored, local) {
            (Some(s), Some(l)) if s == l => {
                self.sync_names(object, &want, &l);
                Ok(l)
            }
            (Some(s), _) => {
                write_atomic(object, &s)?;
                self.sync_names(object, &want, &s);
                Ok(s)
            }
            (None, Some(l)) => Ok(l),
            (None, None) => Err(err!(
                "{}: not in the object store (source {want}) and not built here: `patchkit build` it (m68k toolchain), or wait for CI on main to publish it (a merged change is published by its run)",
                object.display()
            )),
        }
    }

    /// Adopt the store's build of `hash`, the key a builder computed from the sources, as the object and the sidecar in the tree: no index
    /// is needed, the computed key is the truth. False when the store does not hold the build (the caller builds it). The sidecar written is
    /// the store's own, so it equals what a local build would write.
    pub fn adopt_computed(&self, object: &Path, hash: &str) -> Result<bool> {
        let name = object
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| err!("{}: not an object file", object.display()))?;
        let side =
            provenance_path(object).ok_or_else(|| err!("{}: no sidecar path", object.display()))?;
        let side_name = side
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let cached = self.cache_file(hash, name);
        let text = match std::fs::read_to_string(&cached) {
            Ok(t) if check(&t, hash, object).is_ok() => t,
            _ => match self.fetch(object, name, hash, &cached)? {
                Some(t) => t,
                None => return Ok(false),
            },
        };
        let stored_side = self.show(hash, side_name)?;
        if std::fs::read_to_string(&side).ok().as_deref() != Some(stored_side.as_str()) {
            write_atomic(&side, &stored_side)?;
        }
        if std::fs::read_to_string(object).ok().as_deref() != Some(text.as_str()) {
            write_atomic(object, &text)?;
        }
        self.sync_names(object, hash, &text);
        Ok(true)
    }

    /// Make the names sidecar beside `object` the store's (a canonical Rust object has one): written when the store holds it, removed when it
    /// does not (the file left there would belong to another build). Best effort: a reader without names shows the canonical names.
    fn sync_names(&self, object: &Path, want: &str, text: &str) {
        // only a Rust object records its compiler (`rustc` in the toolchain record) and has names
        let Some(side) = names_path(object).filter(|_| text.contains("\"rustc\":")) else {
            return;
        };
        let name = side
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let cached = self.cache_file(want, name);
        let stored = std::fs::read_to_string(&cached).ok().or_else(|| {
            let t = self.show(want, name).ok()?;
            let _ = write_atomic(&cached, &t);
            Some(t)
        });
        match stored {
            Some(t) if std::fs::read_to_string(&side).ok().as_deref() != Some(t.as_str()) => {
                let _ = write_atomic(&side, &t);
            }
            Some(_) => {}
            None => {
                let _ = std::fs::remove_file(&side);
            }
        }
    }

    /// The object of `want` from the branch, cached; None when the branch does not hold it.
    fn fetch(
        &self,
        object: &Path,
        name: &str,
        want: &str,
        cached: &Path,
    ) -> Result<Option<String>> {
        let Ok(text) = self.show(want, name) else {
            return Ok(None);
        };
        let side =
            provenance_path(object).ok_or_else(|| err!("{}: no sidecar path", object.display()))?;
        let side_name = side
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let stored: Provenance = serde_json::from_str(&self.show(want, side_name)?)
            .map_err(|e| err!("{}: stored sidecar: {e}", object.display()))?;
        if stored.source_sha256 != want {
            return Err(err!(
                "{}: the store holds an object built from {}, not {want}",
                object.display(),
                stored.source_sha256
            ));
        }
        check(&text, want, object)?;
        let _ = write_atomic(cached, &text);
        Ok(Some(text))
    }

    fn show(&self, hash: &str, name: &str) -> Result<String> {
        self.show_path(&branch_path(hash, name))
    }

    /// The text of the file `path` of the branch (fetched once per process and remote).
    fn show_path(&self, path: &str) -> Result<String> {
        // one fetch per process and remote
        static FETCHED: Mutex<BTreeSet<(PathBuf, String)>> = Mutex::new(BTreeSet::new());
        if FETCHED
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert((self.top.clone(), self.remote.clone()))
        {
            let spec = format!("+{BRANCH}:{}", self.tracking_ref());
            let _ = git(&self.top, &["fetch", "--quiet", &self.remote, &spec]);
        }
        let spec = format!("{}:{path}", self.tracking_ref());
        let out = git(&self.top, &["show", &spec])?;
        if !out.status.success() {
            return Err(err!(
                "{spec}: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        String::from_utf8(out.stdout).map_err(|e| err!("{spec}: {e}"))
    }
}

/// An object the store returns must parse as an object; the hash is checked against the sidecar by the caller.
fn check(text: &str, want: &str, object: &Path) -> Result<()> {
    Dko::parse(text)
        .map_err(|e| err!("{}: stored object (source {want}): {e}", object.display()))?;
    Ok(())
}

/// Write `text` to `path` through a temporary file in the same folder, so a reader never sees half a file.
fn write_atomic(path: &Path, text: &str) -> Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| err!("{}: {e}", d.display()))?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, text).map_err(|e| err!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| err!("{}: {e}", path.display()))
}
