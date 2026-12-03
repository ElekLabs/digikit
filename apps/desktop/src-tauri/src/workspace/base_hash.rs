//! The hash of a card base written before the hash names (`card/base.img`). Hashing it reads up to 4 GB, so the answer is kept in a file of
//! the workspace's working folder, keyed by the base file's place, size and modification time: an open and a later look-up of the same
//! unchanged file read it once.
use super::bundle::file_sha256;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

/// The name of the cache file in a working folder.
pub(super) const CACHE: &str = "base-hash.json";

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct Entry {
    path: PathBuf,
    size: u64,
    modified_ns: u128,
    sha256: String,
}

impl Entry {
    /// The key of `file` as it is now.
    fn key(file: &Path) -> std::io::Result<(PathBuf, u64, u128)> {
        let meta = fs::metadata(file)?;
        let modified = meta
            .modified()?
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        Ok((file.to_path_buf(), meta.len(), modified))
    }
}

/// Where the hashes of a location's legacy base are kept; none keeps nothing (the file is hashed each time).
#[derive(Clone, Debug, Default)]
pub(super) struct BaseHash {
    cache: Option<PathBuf>,
}

impl BaseHash {
    /// Keep the hash in the working folder `root`.
    pub(super) fn in_folder(root: &Path) -> Self {
        Self {
            cache: Some(root.join(CACHE)),
        }
    }

    /// The SHA-256 of `file`: from the cache when its place, size and time are the same, else read (and cached, when that works).
    pub(super) fn of(&self, file: &Path) -> std::io::Result<String> {
        let (path, size, modified_ns) = Entry::key(file)?;
        if let Some(cache) = &self.cache
            && let Some(entry) = fs::read(cache)
                .ok()
                .and_then(|b| serde_json::from_slice::<Entry>(&b).ok())
            && entry.path == path
            && entry.size == size
            && entry.modified_ns == modified_ns
        {
            return Ok(entry.sha256);
        }
        let sha256 = file_sha256(file)?;
        if let Some(cache) = &self.cache
            && let Some(dir) = cache.parent()
            && fs::create_dir_all(dir).is_ok()
            && let Ok(bytes) = serde_json::to_vec(&Entry {
                path,
                size,
                modified_ns,
                sha256: sha256.clone(),
            })
        {
            // a failed write only costs the next look-up a read
            let _ = super::blob::atomic(dir, CACHE, &bytes);
        }
        Ok(sha256)
    }
}

#[cfg(test)]
mod tests;
