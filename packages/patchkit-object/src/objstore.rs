//! The objects store: where a committed object's bytes come from when the file is not in the checkout.
//!
//! Objects (`x.dko.json`) are large and change on every source edit; their sidecars (`x.dko.prov.json`) are small and name the
//! `source_sha256` the object was built from. The store keeps objects under that hash on an append-only git branch (`objects`) at
//! `objects/<source_sha256>/<file name>`, beside the sidecar of the same build. A reader whose object file is missing reads the hash from
//! the committed sidecar, looks in the local cache (`out/cache/objects/<hash>/`), then on the branch, and checks what it got.
//!
//! The switch is `DIGI_OBJECT_STORE=1`; without it [`Store::from_env`] is `None` and nothing here runs. `DIGI_OBJECT_REMOTE` names the
//! remote (default `origin`); the branch is `objects`.
//!
//! This module is the one owner of "where an object comes from"; [`publish`] adds objects to the branch.
use crate::dko::{Dko, Provenance, provenance_path};
use crate::error::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

pub mod publish;

/// The environment variable that turns the store on (`1`).
pub const SWITCH: &str = "DIGI_OBJECT_STORE";
/// The environment variable that names the remote of the `objects` branch.
pub const REMOTE_VAR: &str = "DIGI_OBJECT_REMOTE";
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
    /// The store of the repository holding `dir`, when the switch is on and `dir` is in a repository.
    pub fn from_env(dir: &Path) -> Option<Store> {
        if std::env::var(SWITCH).ok().as_deref() != Some("1") {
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

    /// The text of the object `object` (a path whose file is missing): the cached copy, else the one on the branch, which is cached.
    /// The committed sidecar of `object` names the hash. Fails when there is no sidecar, no such object, or the object is not the
    /// build the sidecar names.
    pub fn object_text(&self, object: &Path) -> Result<String> {
        let name = object
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| err!("{}: not an object file", object.display()))?;
        let want = Provenance::read(object)
            .ok_or_else(|| {
                err!(
                    "{}: no provenance sidecar, so the store cannot say which object this is",
                    object.display()
                )
            })?
            .source_sha256;
        let cached = self.cache_file(&want, name);
        if let Ok(t) = std::fs::read_to_string(&cached)
            && check(&t, &want, object).is_ok()
        {
            return Ok(t);
        }
        let text = self.show(&want, name).map_err(|e| {
            err!(
                "{}: not in the object store (source {want}): {e}",
                object.display()
            )
        })?;
        let side =
            provenance_path(object).ok_or_else(|| err!("{}: no sidecar path", object.display()))?;
        let side_name = side
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let stored: Provenance = serde_json::from_str(&self.show(&want, side_name)?)
            .map_err(|e| err!("{}: stored sidecar: {e}", object.display()))?;
        if stored.source_sha256 != want {
            return Err(err!(
                "{}: the store holds an object built from {}, not {want}",
                object.display(),
                stored.source_sha256
            ));
        }
        check(&text, &want, object)?;
        if let Some(d) = cached.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(&cached, &text);
        Ok(text)
    }

    fn show(&self, hash: &str, name: &str) -> Result<String> {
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
        let spec = format!("{}:{}", self.tracking_ref(), branch_path(hash, name));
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
