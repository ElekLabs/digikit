//! The directory of a ready pair: staged under a temporary name, published whole, discarded when incomplete.

use std::{
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

/// Drop an unusable cached pair. Rename it aside first, then remove it: another lane may have republished meanwhile, and a rename
/// never leaves a mixed pair. A missing entry is fine.
pub fn discard_pair(pair: &Path) {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let aside = pair.with_file_name(format!(
        "{}.bad-{}-{nanos}",
        pair.file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        std::process::id()
    ));
    if std::fs::rename(pair, &aside).is_ok() {
        let _ = std::fs::remove_dir_all(&aside);
    }
}

/// A staging dir name inside the snapshot root for the cold boot of `stem`: unique per process and call.
#[cfg_attr(not(feature = "sharc"), allow(dead_code))]
pub fn pair_staging_name(stem: &str) -> String {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!(
        ".tmp-{stem}-{}-{nanos:x}-{}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    )
}

/// Publish the staged ready pair `tmp` as `pair` with one directory rename, so a reader never sees a `.dsp` of one boot with a
/// `.snap` of another. When `pair` already holds a snapshot, the first writer wins: `tmp` is removed and this gives `Ok(false)`.
/// A `pair` dir without a snapshot is an incomplete leftover: it is removed and the rename is tried once more.
/// On an error `tmp` is removed too.
#[cfg_attr(not(feature = "sharc"), allow(dead_code))]
pub fn publish_pair(tmp: &Path, pair: &Path) -> std::io::Result<bool> {
    let mut retried = false;
    loop {
        match std::fs::rename(tmp, pair) {
            Ok(()) => return Ok(true),
            Err(_) if pair.join("digi-audio-m5.snap").is_file() => {
                let _ = std::fs::remove_dir_all(tmp);
                return Ok(false);
            }
            Err(e) if retried => {
                let _ = std::fs::remove_dir_all(tmp);
                return Err(e);
            }
            Err(_) => {
                retried = true;
                let _ = std::fs::remove_dir_all(pair);
            }
        }
    }
}

#[cfg(test)]
mod tests;
