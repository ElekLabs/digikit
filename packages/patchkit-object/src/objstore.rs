//! The objects store: where the bytes of a core object come from.
//!
//! Objects (`x.dko.json`) are large and change on every source edit, so they are not committed, and neither are their sidecars
//! (`x.dko.prov.json`, which name the `source_sha256` the object was built from): both are build output. The store keeps objects under that
//! hash on an append-only git branch (`objects`) at `objects/<source_sha256>/<file name>`, beside the sidecar of the same build, and one
//! index per main commit (`objects/index/<commit>.json`, see [`index`]). The key of a core object is the hash a builder computes from the
//! sources now ([`crate::keys::Keys`]); without one, the index of the merge base names it while the tree is unchanged since. A reader looks in
//! the local cache (`out/cache/objects/<hash>/`), then on the branch, checks what it got, and makes the object file in the tree equal to it.
//! An object the branch does not hold is a local build that is not published yet: the file in the tree stands.
//!
//! `DIGI_OBJECT_REMOTE` names the remote (default `origin`); the branch is `objects`.
//!
//! This module is the one owner of "where an object comes from"; [`publish`] adds objects to the branch.
use crate::dko::{Dko, Origin, Provenance, names_path, provenance_path};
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

    /// The text of the object file `object`, which a committed sidecar names: the file when its origin note says it is the build of that
    /// sidecar, else the store's build, which is written to the file with its note. Fails when neither holds it (see [`current_text`]).
    pub fn object_text(&self, object: &Path) -> Result<String> {
        self.object_text_with(object, &NoKeys)
    }

    /// [`Store::object_text`] with a builder that can compute the key of a core object: the key is never taken from a sidecar the sources
    /// have not vouched for (see [`Store::key_of`]).
    pub fn object_text_with(&self, object: &Path, keys: &dyn Keys) -> Result<String> {
        let want = self.key_of(object, keys)?;
        current_text(object, &want, Some(self))?.ok_or_else(|| not_current(object, &want))
    }

    /// Make the file `object` the store's build of the sources `want`: the cache, then the branch. The file is written when it is missing or
    /// differs, with its origin note and its names; a write that fails (a read-only checkout) is a warning, and the text is still returned.
    /// None when no store holds the object.
    pub fn adopt(&self, object: &Path, want: &str) -> Result<Option<String>> {
        let name = object
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| err!("{}: not an object file", object.display()))?;
        let cached = self.cache_file(want, name);
        // another local store of built objects is asked here, before the cache and the branch
        let stored = match std::fs::read_to_string(&cached) {
            Ok(t) if check(&t, want, object).is_ok() => Some(t),
            _ => self.fetch(object, name, want, &cached)?,
        };
        let Some(text) = stored else {
            return Ok(None);
        };
        let written = (|| -> Result<()> {
            if std::fs::read_to_string(object).ok().as_deref() != Some(text.as_str()) {
                write_atomic(object, &text)?;
            }
            // the sidecar is the store's own text of that build (the bytes a local build writes); it is ignored build output now
            if let Some(side) = provenance_path(object) {
                let side_name = side
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default();
                let stored = self.show(want, side_name)?;
                if std::fs::read_to_string(&side).ok().as_deref() != Some(stored.as_str()) {
                    write_atomic(&side, &stored)?;
                }
            }
            // the note goes after the file: a reader that sees the new file beside an old note finds it unknown, never the reverse
            Origin::write(object, want, text.as_bytes()).map_err(|e| err!("{e}"))
        })();
        if let Err(e) = written {
            warn_once(
                object,
                &format!(
                    "the store's object could not be written here ({e}); it is used without being recorded"
                ),
            );
            return Ok(Some(text));
        }
        self.sync_names(object, want, &text);
        Ok(Some(text))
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

    pub(crate) fn show(&self, hash: &str, name: &str) -> Result<String> {
        self.show_path(&branch_path(hash, name))
    }

    /// The text of the file `path` of the branch (fetched once per process and remote).
    pub(crate) fn show_path(&self, path: &str) -> Result<String> {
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
pub(crate) fn write_atomic(path: &Path, text: &str) -> Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| err!("{}: {e}", d.display()))?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, text).map_err(|e| err!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| err!("{}: {e}", path.display()))
}

/// The hash of the sources a committed sidecar names for `object`.
pub fn wanted(object: &Path) -> Result<String> {
    Ok(Provenance::read(object)
        .ok_or_else(|| {
            err!(
                "{}: no provenance sidecar, so the store cannot say which object this is",
                object.display()
            )
        })?
        .source_sha256)
}

/// The one lookup order for a core object file whose sources hash to `want`, the answer to "is the file on disk the object of these sources?":
/// 1. the file, when its origin note says it was built from `want` (no store is asked);
/// 2. the store's build of `want` (local stores, the cache, the branch), written to the file with its note;
/// 3. nothing: None. The caller builds, or reports it with [`not_current`]. The file that is there is never taken in silence.
///
/// `store` is None when there is none (`DIGI_OBJECT_STORE=off`, not in a repository): a file with no matching note cannot be checked there,
/// so it is used and a warning on stderr says so (a copied module, a fixture). Fails when the store holds a wrong object.
pub fn current_text(object: &Path, want: &str, store: Option<&Store>) -> Result<Option<String>> {
    if let Ok(bytes) = std::fs::read(object)
        && Origin::holds(object, &bytes, want)
        && let Ok(text) = String::from_utf8(bytes)
    {
        return Ok(Some(text));
    }
    match store {
        Some(s) => s.adopt(object, want),
        None => Ok(std::fs::read_to_string(object).ok().inspect(|_| {
            warn_once(
                object,
                &format!("no objects store here, so the file cannot be checked against sources {want}; it is used as it is"),
            )
        })),
    }
}

/// Say `what` about `object` on stderr, once per process and file and text.
fn warn_once(object: &Path, what: &str) {
    static SAID: Mutex<BTreeSet<(PathBuf, String)>> = Mutex::new(BTreeSet::new());
    if SAID
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert((object.to_path_buf(), what.to_string()))
    {
        eprintln!("warning: {}: {what}", object.display());
    }
}

/// How a toolchain is installed when the object is not in the store and no build is possible (the ColdFire one; docs/PATCHING.md).
pub const INSTALL_M68K: &str = "uv run python -m tools.patchkit.pk_toolchains m68k";

/// The one text of an object nobody can supply, said by every reader and by the build: names the object, the sources it must be the build of,
/// what the file there is, and the three ways out. `install` is the command that installs the toolchain the object needs.
pub fn not_current(object: &Path, want: &str) -> Error {
    not_supplied(object, want, INSTALL_M68K)
}

/// [`not_current`] with the install command of the toolchain the build missed.
pub fn not_supplied(object: &Path, want: &str, install: &str) -> Error {
    let file = object.display();
    err!(
        "{file}: this is not the object of the current sources, and the objects store has none for them.\n  wanted: the build of sources {want}\n  the file there: {}\n  fetch it: `dist/patchkit/patchkit --root . objects fetch {file}` (after a fresh merge CI has to publish it first: wait for its run on main)\n  or build it: `{install}` installs the toolchain, then `dist/patchkit/patchkit --root . build` the module",
        Origin::describe(object)
    )
}
