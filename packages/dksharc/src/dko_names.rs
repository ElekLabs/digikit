//! The readable names of a canonical object (`x.dko.names.json` for `x.dko.json`).
//!
//! A Rust object is canonical (`patchkit-build`'s `canon`): its compiler-named sections and local symbols carry a name made of the
//! content (`.text.@3fa9...`), not the crate and module path of the mangled name, so moving or renaming code gives the same object. The
//! sidecar keeps what the compiler called them, for the readers that show names (address maps, size and owner reports, the object diff,
//! the line table): [`Dko::named`] gives the object back with those names, in the same order. The sidecar is never part of a key
//! of a pack or of a test, and a reader without it shows the canonical names.

use crate::dko::{Dko, OBJECT_SUFFIX};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const NAMES_SUFFIX: &str = ".dko.names.json";
pub const NAMES_FORMAT: &str = "dk-dko-names";

/// Canonical name -> the name the compiler gave it, for sections and for local symbols.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct Names {
    pub format: String,
    #[serde(default)]
    pub sections: BTreeMap<String, String>,
    #[serde(default)]
    pub symbols: BTreeMap<String, String>,
}

/// The names sidecar of the object `object` (`x.dko.json` -> `x.dko.names.json`); a path that is not an object file has none.
pub fn names_path(object: &Path) -> Option<PathBuf> {
    let name = object.file_name()?.to_str()?.strip_suffix(OBJECT_SUFFIX)?;
    Some(object.with_file_name(format!("{name}{NAMES_SUFFIX}")))
}

impl Names {
    pub fn new(sections: BTreeMap<String, String>, symbols: BTreeMap<String, String>) -> Names {
        Names {
            format: NAMES_FORMAT.into(),
            sections,
            symbols,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.sections.is_empty() && self.symbols.is_empty()
    }

    pub fn parse(text: &str) -> Result<Names, String> {
        let n: Names = serde_json::from_str(text).map_err(|e| format!("names json: {e}"))?;
        if n.format != NAMES_FORMAT {
            return Err(format!("names format {:?} is not {NAMES_FORMAT}", n.format));
        }
        Ok(n)
    }

    /// The names sidecar of the object file `object`; None when there is none or it does not parse.
    pub fn read(object: &Path) -> Option<Names> {
        let text = std::fs::read_to_string(names_path(object)?).ok()?;
        Names::parse(&text).ok()
    }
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
        let sym = |n: &str| {
            if let Some(s) = n.strip_prefix(".sec.") {
                return format!(".sec.{}", sec(s));
            }
            names
                .symbols
                .get(n)
                .cloned()
                .unwrap_or_else(|| n.to_string())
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
