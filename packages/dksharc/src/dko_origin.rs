//! The origin note of an object file (`x.dko.origin.json` for `x.dko.json`): from which sources the file on disk was built.
//!
//! An object is git-ignored and its provenance sidecar (`x.dko.prov.json`) is committed, so after a merge or a checkout the sidecar can be
//! newer than the object beside it. The sidecar says what the object should be; the note, written by whatever puts the file there (a build,
//! the objects store, a restore of a cache), says what the file is: the `source_sha256` of the build and the SHA-256 of the file's own bytes.
//! The file is the object of some sources only when a note names those sources and the hash of the very bytes.
//! No note, a note that does not parse, or a note of another file means unknown, and unknown means the file is replaced.
//!
//! [`Origin::holds`] is the one answer to "is this file the object of these sources?"; every reader asks it. The note is git-ignored, goes
//! with the object wherever it is copied, and is no input of any key.

use crate::dko::OBJECT_SUFFIX;
use crate::dko_names::sha256_hex;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const ORIGIN_SUFFIX: &str = ".dko.origin.json";
pub const ORIGIN_FORMAT: &str = "dk-dko-origin";

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct Origin {
    pub format: String,
    /// The `source_sha256` of the sources the file was built from.
    pub source_sha256: String,
    /// The SHA-256 of the object file's bytes the note belongs to.
    pub object_sha256: String,
}

/// The note of the object `object` (`x.dko.json` -> `x.dko.origin.json`); a path that is not an object file has none.
pub fn origin_path(object: &Path) -> Option<PathBuf> {
    let name = object.file_name()?.to_str()?.strip_suffix(OBJECT_SUFFIX)?;
    Some(object.with_file_name(format!("{name}{ORIGIN_SUFFIX}")))
}

impl Origin {
    /// The note of the object whose file bytes are `object_bytes`, built from the sources `source_sha256`.
    pub fn new(source_sha256: &str, object_bytes: &[u8]) -> Origin {
        Origin {
            format: ORIGIN_FORMAT.into(),
            source_sha256: source_sha256.into(),
            object_sha256: sha256_hex(object_bytes),
        }
    }

    /// The note beside `object`; None when there is none or it does not parse.
    pub fn read(object: &Path) -> Option<Origin> {
        let text = std::fs::read_to_string(origin_path(object)?).ok()?;
        let o: Origin = serde_json::from_str(&text).ok()?;
        (o.format == ORIGIN_FORMAT).then_some(o)
    }

    /// Is the file `object`, whose bytes are `bytes`, the object built from the sources `want`? The note must name `want` and the hash of `bytes`.
    pub fn holds(object: &Path, bytes: &[u8], want: &str) -> bool {
        Origin::read(object)
            .is_some_and(|o| o.source_sha256 == want && o.object_sha256 == sha256_hex(bytes))
    }

    /// What the file `object` is, for a message: the sources its note names, or why it names none.
    pub fn describe(object: &Path) -> String {
        let Ok(bytes) = std::fs::read(object) else {
            return "no file".into();
        };
        match Origin::read(object) {
            None => "a file without an origin note".into(),
            Some(o) if o.object_sha256 != sha256_hex(&bytes) => {
                format!(
                    "a file that is not the one its origin note ({}) names",
                    o.source_sha256
                )
            }
            Some(o) => o.source_sha256,
        }
    }

    /// Write the note of `object`, whose file bytes are `bytes`, built from `source_sha256`. A note that already says so is left alone.
    pub fn write(object: &Path, source_sha256: &str, bytes: &[u8]) -> Result<(), String> {
        let side = origin_path(object)
            .ok_or_else(|| format!("{}: not an object file", object.display()))?;
        let mut text = serde_json::to_string_pretty(&Origin::new(source_sha256, bytes))
            .map_err(|e| e.to_string())?;
        text.push('\n');
        if std::fs::read_to_string(&side).is_ok_and(|t| t == text) {
            return Ok(());
        }
        let tmp = side.with_extension(format!("tmp{}", std::process::id()));
        std::fs::write(&tmp, &text).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &side).map_err(|e| format!("{}: {e}", side.display()))
    }
}
