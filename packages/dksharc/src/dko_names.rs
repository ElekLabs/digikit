//! The readable names of a canonical object (`x.dko.names.json` for `x.dko.json`).
//!
//! A Rust object is canonical (`patchkit-build`'s `canon`): its compiler-named sections carry a name made of the content (`.text.@3fa9...`),
//! not the crate and module path of the mangled name, so moving or renaming code gives the same object. The sidecar keeps what the compiler
//! called them, for the readers that show names (address maps, size and owner reports, the object diff, the line table):
//! [`Dko::named`] gives the object back with those names, in the same order. The sidecar is never part of a key
//! of a pack or of a test, and a reader without it shows the canonical names.

use crate::dko::{Dko, OBJECT_SUFFIX};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const NAMES_SUFFIX: &str = ".dko.names.json";
pub const NAMES_FORMAT: &str = "dk-dko-names";

/// Canonical section name -> the name the compiler gave it.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct Names {
    pub format: String,
    /// The SHA-256 of the object file the names belong to: a sidecar left beside another build of the object is not shown.
    #[serde(default)]
    pub object_sha256: String,
    #[serde(default)]
    pub sections: BTreeMap<String, String>,
}

/// The names sidecar of the object `object` (`x.dko.json` -> `x.dko.names.json`); a path that is not an object file has none.
pub fn names_path(object: &Path) -> Option<PathBuf> {
    let name = object.file_name()?.to_str()?.strip_suffix(OBJECT_SUFFIX)?;
    Some(object.with_file_name(format!("{name}{NAMES_SUFFIX}")))
}

impl Names {
    pub fn new(sections: BTreeMap<String, String>) -> Names {
        Names {
            format: NAMES_FORMAT.into(),
            object_sha256: String::new(),
            sections,
        }
    }

    /// These names for the object whose file text is `object_text`.
    pub fn tied_to(mut self, object_text: &str) -> Names {
        self.object_sha256 = sha256_hex(object_text.as_bytes());
        self
    }

    pub fn is_empty(&self) -> bool {
        self.sections.is_empty()
    }

    pub fn parse(text: &str) -> Result<Names, String> {
        let n: Names = serde_json::from_str(text).map_err(|e| format!("names json: {e}"))?;
        if n.format != NAMES_FORMAT {
            return Err(format!("names format {:?} is not {NAMES_FORMAT}", n.format));
        }
        Ok(n)
    }

    /// The names of the object file `object`: its sidecar, when it is there and belongs to this very file. Without them the readers show
    /// the canonical names, and a canonical object (names made of a fingerprint, `@`) gets a line on stderr, once, that says so: wrong
    /// names in a crash report would mislead, the canonical ones only say less.
    pub fn read(object: &Path) -> Option<Names> {
        let bytes = std::fs::read(object).ok()?;
        let side = names_path(object)?;
        let found = std::fs::read_to_string(&side)
            .ok()
            .map(|t| Names::parse(&t));
        match found {
            Some(Ok(n)) if n.object_sha256 == sha256_hex(&bytes) => Some(n),
            Some(Ok(_)) => {
                say_once(&format!(
                    "{} belongs to another build of {}",
                    side.display(),
                    object.display()
                ));
                None
            }
            Some(Err(e)) => {
                say_once(&format!("{}: {e}", side.display()));
                None
            }
            None => {
                if String::from_utf8_lossy(&bytes).contains(".@") {
                    say_once(&format!("{} is missing", side.display()));
                }
                None
            }
        }
    }
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// One line on stderr per process: the names of an object are not available, the canonical ones are shown.
fn say_once(why: &str) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| eprintln!("names: {why}: showing the canonical names (`@` and a hash) of the code the compiler named (rebuild the object for its names)"));
}

impl Dko {
    /// The object with the compiler's names back, section order unchanged: what a reader that shows names reads. Names the table does not
    /// hold stay as they are, so an object that was never canonical comes back as it is.
    pub fn named(&self, names: &Names) -> Dko {
        let sec = |n: &str| {
            names
                .sections
                .get(n)
                .cloned()
                .unwrap_or_else(|| n.to_string())
        };
        let sym = |n: &str| match n.strip_prefix(".sec.") {
            Some(s) => format!(".sec.{}", sec(s)),
            None => n.to_string(),
        };
        let mut o = self.clone();
        for s in &mut o.sections {
            s.name = sec(&s.name);
        }
        for s in &mut o.symbols {
            s.name = sym(&s.name);
            s.section = s.section.as_deref().map(sec);
        }
        for r in &mut o.relocs {
            r.section = sec(&r.section);
            r.symbol = sym(&r.symbol);
        }
        o
    }
}

#[cfg(test)]
mod tests;
