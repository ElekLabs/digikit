//! A blob: an immutable file (or, for a DSP report, a folder) named by a hash of its content. The document names blobs; a location holds
//! them under the names its layout gives. Writing a blob that exists does nothing.
use super::{document::problem, sparse};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

/// What a document names. The key is the hash (or token, or file name) the place is built from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Blob {
    /// The card base image, named by its content identity (`emulator.card.baseSha256`).
    Base(String),
    /// The card overlay, named by the SHA-256 of its bytes (`emulator.card.checkpoint`).
    Overlay(String),
    /// The emulator snapshot pair, named by its token (`emulator.resume.token`): the ColdFire part and the DSP part, both gzip.
    Snapshot(String),
    /// An attachment, by file name (`attachments/<sha256>.<ext>`).
    Attachment(String),
    /// A DSP report folder, by the digest of its `quality.json` (`dsp/<digest>/`).
    Report(String),
}

impl Blob {
    /// The places of the blob, relative to a location. A snapshot has two; all of them exist or the blob does not.
    pub(super) fn parts(&self) -> Vec<PathBuf> {
        match self {
            Self::Base(sha) => vec![format!("card/base/{sha}.img").into()],
            Self::Overlay(sha) => vec![format!("card/{sha}.overlay").into()],
            Self::Snapshot(token) => vec![
                format!("snapshots/{token}.snap.gz").into(),
                format!("snapshots/{token}.dsp.gz").into(),
            ],
            Self::Attachment(name) => vec![format!("attachments/{name}").into()],
            Self::Report(digest) => vec![format!("dsp/{digest}").into()],
        }
    }

    fn is_folder(&self) -> bool {
        matches!(self, Self::Report(_))
    }

    pub(super) fn is_base(&self) -> bool {
        matches!(self, Self::Base(_))
    }
}

/// How a part reaches a location: a folder is copied whole, a card base is linked or cloned (it is large and never changes), the rest
/// is copied.
fn put_part(blob: &Blob, from: &Path, to: &Path) -> io::Result<()> {
    let parent = to.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(parent)?;
    let tmp = tempfile::Builder::new().prefix(".tmp").tempdir_in(parent)?;
    let staged = tmp.path().join("blob");
    if blob.is_folder() {
        copy_folder(from, &staged)?;
    } else if blob.is_base() {
        // the same volume links (no copy); another one clones or copies without the empty extents
        fs::hard_link(from, &staged).or_else(|_| sparse::copy(from, &staged))?;
    } else {
        fs::copy(from, &staged)?;
        File::open(&staged)?.sync_all()?;
    }
    fs::rename(&staged, to)?;
    sync_folder(parent)
}

/// Copy a folder of regular files. A link is not followed: only the folder's own files are copied.
pub(super) fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target)?;
            File::open(&target)?.sync_all()?;
        }
    }
    Ok(())
}

/// What `persist` does to the disk, one call per step, so a test can stop it between any two.
pub(super) trait Writer {
    /// Put one part of `blob` (from `from`) at `to`: a temp file next to it, fsynced, then renamed.
    fn put(&self, blob: &Blob, from: &Path, to: &Path) -> Result<(), String>;
    /// Replace the document in `root` with `bytes`: a temp file, fsynced, renamed, and the folder fsynced.
    fn commit(&self, root: &Path, name: &str, bytes: &[u8]) -> Result<(), String>;
    /// Delete a file or a folder (what is not there is not an error).
    fn remove(&self, path: &Path) -> Result<(), String>;
}

pub(super) struct Disk;

impl Writer for Disk {
    fn put(&self, blob: &Blob, from: &Path, to: &Path) -> Result<(), String> {
        put_part(blob, from, to).map_err(problem)
    }

    fn commit(&self, root: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
        atomic(root, name, bytes)
    }

    fn remove(&self, path: &Path) -> Result<(), String> {
        let gone = match fs::symlink_metadata(path) {
            Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
            Ok(_) => fs::remove_file(path),
            Err(_) => return Ok(()),
        };
        match gone {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(problem(error)),
            _ => Ok(()),
        }
    }
}

/// Write `bytes` as `dir/name`: a temp file in `dir`, fsynced, renamed over the name, the folder fsynced.
pub(super) fn atomic(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    let mut tmp = NamedTempFile::new_in(dir).map_err(problem)?;
    tmp.write_all(bytes).map_err(problem)?;
    tmp.as_file().sync_all().map_err(problem)?;
    tmp.persist(dir.join(name)).map_err(problem)?;
    sync_folder(dir).map_err(problem)
}

fn sync_folder(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    File::open(dir)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

/// The names of the temporary files and folders a write that stopped can leave (`tempfile`'s default prefix, and the one `put_part` uses).
pub(super) fn is_temporary(name: &str) -> bool {
    name.starts_with(".tmp")
}
