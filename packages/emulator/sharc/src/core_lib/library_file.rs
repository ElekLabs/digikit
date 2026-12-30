//! The file a loaded core library came from, held open so its bytes can be named later.

use std::{
    fs::{File, Metadata},
    io::Read,
    path::{Path, PathBuf},
    sync::OnceLock,
    time::SystemTime,
};

#[cfg(test)]
mod tests;

/// Which file, with which content as far as the file system tells.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
    #[cfg(unix)]
    node: (u64, u64),
    len: u64,
    modified: Option<SystemTime>,
}

impl Stamp {
    fn of(meta: &Metadata) -> Self {
        Self {
            #[cfg(unix)]
            node: {
                use std::os::unix::fs::MetadataExt;
                (meta.dev(), meta.ino())
            },
            len: meta.len(),
            modified: meta.modified().ok(),
        }
    }
}

/// One loaded library's file. The handle is kept: a file renamed over the path does not change what it reads.
pub struct LibraryFile {
    /// None when the file that was loaded cannot be told.
    opened: Option<(File, Stamp)>,
    digest: OnceLock<Option<[u8; 32]>>,
}

impl LibraryFile {
    /// Open `path`, run `load` and keep the handle only when the file `load` says it loaded is the one that was opened.
    pub fn while_loading<T>(
        path: &Path,
        load: impl FnOnce() -> Result<(T, PathBuf), String>,
    ) -> Result<(T, Self), String> {
        let before = File::open(path)
            .and_then(|file| Ok((Stamp::of(&file.metadata()?), file)))
            .ok();
        let (value, image) = load()?;
        let opened = before.and_then(|(stamp, file)| {
            let now = Stamp::of(&std::fs::metadata(image).ok()?);
            (now == stamp).then_some((file, stamp))
        });
        let library = Self {
            opened,
            digest: OnceLock::new(),
        };
        Ok((value, library))
    }

    /// `hash` of the loaded bytes, computed by the first call. None when they cannot be read as they were loaded: the
    /// file was replaced during the load, or rewritten in place since.
    pub fn digest(&self, hash: impl FnOnce(&[u8]) -> [u8; 32]) -> Option<[u8; 32]> {
        *self.digest.get_or_init(|| {
            let (file, stamp) = self.opened.as_ref()?;
            let same = || file.metadata().is_ok_and(|m| Stamp::of(&m) == *stamp);
            let mut bytes = Vec::with_capacity(stamp.len as usize);
            let mut reader = file;
            reader.read_to_end(&mut bytes).ok()?;
            (same() && bytes.len() as u64 == stamp.len).then(|| hash(&bytes))
        })
    }
}
