//! Pure immediate-child projection from a complete generic catalogue scan.
//! Retains the smallest N unique child paths after an exclusive continuation.
//! No I/O, heap, implicit scan, sample filtering, or content validation occurs.
//! Any error invalidates staged output; callers must discard it.
//! Every page requires another complete scan: O(table size) input work per page,
//! with O(N) retained entries. Continuation pages must replay the same valid
//! snapshot; the caller owns generation consistency across pages too. This is
//! not a measured latency/speed guarantee.
use super::catalog::CatalogEntry;
use super::*;

const DIRECTORY: Entry = Entry {
    first: 0,
    size: 0,
    kind: KIND_DIR,
    sha: [0; 32],
};
const EMPTY: CatalogEntry = CatalogEntry {
    path: [0; PATH_BYTES],
    entry: DIRECTORY,
};

/// A completed page, sorted by full path bytes. Directories have canonical zero
/// metadata; files retain their exact Entry, including SHA (not validated here).
pub struct DirectoryPage<'a> {
    pub entries: &'a [CatalogEntry],
    /// More distinct matching children exist after this page, not just more raw
    /// rows. Use its last full path as the next exclusive continuation key.
    pub more: bool,
}

/// Owns input paths and fixed page storage; never retains caller input buffers.
/// Conflict checks cover retained selected children only, not the whole table.
/// Rejected/evicted larger keys cannot reenter as the retained cutoff decreases.
/// All malformed paths/kinds and requested-path/ancestor-file errors are global.
pub struct DirectoryCollector<const N: usize> {
    directory: [u8; PATH_BYTES],
    directory_len: usize,
    after: [u8; PATH_BYTES],
    entries: [CatalogEntry; N],
    len: usize,
    exists: bool,
    more: bool,
    error: i32,
    finished: bool,
}

/// Non-NUL byte slices at the boundary; reuse store path rules on an owned,
/// terminated copy so embedded NUL cannot silently shorten an input path.
fn owned_path(path: &[u8], root: bool) -> Result<[u8; PATH_BYTES], i32> {
    if path.len() > PATH_MAX || path.contains(&0) {
        return Err(E_BAD_STORE);
    }
    let mut out = [0; PATH_BYTES];
    out[..path.len()].copy_from_slice(path);
    if (path.is_empty() && root) || unsafe { path_ok(out.as_ptr(), PATH_BYTES) } == Some(path.len())
    {
        Ok(out)
    } else {
        Err(E_BAD_STORE)
    }
}

impl<const N: usize> DirectoryCollector<N> {
    /// Canonical non-NUL path bytes; empty directory means the always-existing
    /// root. `after`, if present, must be a full immediate-child path in this
    /// directory; it need not still exist. There is no virtual mount/root flag.
    pub fn new(directory: &[u8], after: Option<&[u8]>) -> Result<Self, i32> {
        if N == 0 {
            return Err(E_BAD_STORE);
        }
        let path = owned_path(directory, true)?;
        let mut key = [0; PATH_BYTES];
        if let Some(after) = after {
            key = owned_path(after, false)?;
            let start = if directory.is_empty() {
                0
            } else {
                directory.len() + 1
            };
            if after.len() <= start
                || (!directory.is_empty()
                    && (!after.starts_with(directory) || after[directory.len()] != b'/'))
                || after[start..].contains(&b'/')
            {
                return Err(E_BAD_STORE);
            }
        }
        Ok(Self {
            directory: path,
            directory_len: directory.len(),
            after: key,
            entries: [EMPTY; N],
            len: 0,
            exists: directory.is_empty(),
            more: false,
            error: 0,
            finished: false,
        })
    }

    fn fail<T>(&mut self, error: i32) -> Result<T, i32> {
        self.error = error;
        Err(error)
    }

    fn retain(&mut self, child: CatalogEntry) -> Result<(), i32> {
        if child.path <= self.after {
            return Ok(());
        }
        let mut at = 0;
        while at < self.len && self.entries[at].path < child.path {
            at += 1;
        }
        if at < self.len && self.entries[at].path == child.path {
            if self.entries[at].entry != child.entry {
                return self.fail(E_BAD_STORE);
            }
            return Ok(());
        }
        if self.len == N {
            self.more = true;
            if at == N {
                return Ok(());
            }
        } else {
            self.len += 1;
        }
        let mut i = self.len - 1;
        while i > at {
            self.entries[i] = self.entries[i - 1];
            i -= 1;
        }
        self.entries[at] = child;
        Ok(())
    }

    /// Feed any owned catalogue chunk, in any order. Empty input is progress,
    /// never EOF. Errors are sticky and invalidate all retained output. Files at
    /// the requested directory or any ancestor return E_NOT_FOUND. Only selected
    /// child conflicts are audited; malformed paths/kinds are rejected globally.
    pub fn feed(&mut self, entries: &[CatalogEntry]) -> Result<(), i32> {
        if self.error != 0 {
            return Err(self.error);
        }
        if self.finished {
            return self.fail(crate::E_FORMAT);
        }
        for value in entries {
            let n = match unsafe { path_ok(value.path.as_ptr(), PATH_BYTES) } {
                Some(n) => n,
                None => return self.fail(E_BAD_STORE),
            };
            if value.entry.kind != KIND_FILE && value.entry.kind != KIND_DIR {
                return self.fail(E_BAD_STORE);
            }
            let path = &value.path[..n];
            let directory = &self.directory[..self.directory_len];
            if path == directory {
                if value.entry.kind == KIND_FILE {
                    return self.fail(E_NOT_FOUND);
                }
                self.exists = true;
                continue;
            }
            if value.entry.kind == KIND_FILE
                && directory.starts_with(path)
                && directory.get(n) == Some(&b'/')
            {
                return self.fail(E_NOT_FOUND);
            }
            let start = if directory.is_empty() {
                0
            } else {
                if !path.starts_with(directory) || path.get(directory.len()) != Some(&b'/') {
                    continue;
                }
                directory.len() + 1
            };
            self.exists = true;
            let mut end = start;
            while end < n && path[end] != b'/' {
                end += 1;
            }
            let mut child = EMPTY;
            child.path[..end].copy_from_slice(&path[..end]);
            if end == n && value.entry.kind == KIND_FILE {
                child.entry = value.entry;
            }
            self.retain(child)?;
        }
        Ok(())
    }

    /// `Ok(())` explicitly attests that the caller fed the ENTIRE raw scan to EOF
    /// and validated its generation. This pure collector cannot prove either;
    /// use the cursor's actual result, not an empty filtered chunk, as completion.
    /// Pass any scan/generation failure here to invalidate the page permanently.
    /// No SHA/PCM validation, lease, READY state, or publication follows.
    pub fn finish(&mut self, scan_result: Result<(), i32>) -> Result<(), i32> {
        if self.error != 0 {
            return Err(self.error);
        }
        if let Err(error) = scan_result {
            return self.fail(if error == OK { E_BAD_STORE } else { error });
        }
        if !self.exists {
            return self.fail(E_NOT_FOUND);
        }
        self.finished = true;
        Ok(())
    }

    /// No partial page is exposed. An early observation returns E_BUSY without
    /// ending collection; any sticky error remains visible after finish too.
    pub fn page(&self) -> Result<DirectoryPage<'_>, i32> {
        if self.error != 0 {
            return Err(self.error);
        }
        if !self.finished {
            return Err(crate::E_BUSY);
        }
        Ok(DirectoryPage {
            entries: &self.entries[..self.len],
            more: self.more,
        })
    }
}

#[cfg(test)]
mod tests;
