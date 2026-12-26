//! The readable names of a module map (`X.addrmap.names.json` for `X.addrmap.json`).
//!
//! The map of a pack is made from a canonical Rust object (`patchkit-build`'s `canon`): the functions the compiler named are `@<hash>`
//! there, so moving or renaming code gives the same map, and the map can be an input of a test key. The sidecar keeps what the compiler
//! called them (`dkrt_svc_machines::voices::voice_rows::VoiceRows::publish`), for the tools that show names to people (crash report, profile, sizes, coverage). It is
//! tied to the map it was made for by the SHA-256 of the map's text, and never part of a key.

use crate::AddrMap;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const NAMES_SUFFIX: &str = ".addrmap.names.json";
pub const NAMES_FORMAT: &str = "dk-addrmap-names";

/// Canonical entry name -> the name the compiler gave it.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct AddrNames {
    pub format: String,
    /// The SHA-256 of the text of the map these names belong to (`AddrMap::to_json`, as written).
    pub map_sha256: String,
    /// The hash of the sources of the object the map was made from (its provenance sidecar): it follows the sources, not the bytes, so
    /// it is here and not in the map, which a move leaves as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_sha256: Option<String>,
    pub names: BTreeMap<String, String>,
}

/// The names sidecar of the map file `map` (`x.addrmap.json` -> `x.addrmap.names.json`); a path that is not a map file has none.
pub fn names_path(map: &Path) -> Option<PathBuf> {
    let name = map.file_name()?.to_str()?.strip_suffix(".addrmap.json")?;
    Some(map.with_file_name(format!("{name}{NAMES_SUFFIX}")))
}

pub fn sha256_hex(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Does the map hold a name that only a sidecar can make readable (a canonical `@hash`)?
fn has_canonical(map: &AddrMap) -> bool {
    map.entries.iter().any(|e| e.name.starts_with('@'))
}

impl AddrNames {
    /// The names of the entries of `map` that `readable` renames (canonical name -> readable name), tied to the text of `map`.
    pub fn of(map: &AddrMap, readable: &BTreeMap<String, String>) -> Option<AddrNames> {
        let names: BTreeMap<String, String> = map
            .entries
            .iter()
            .filter_map(|e| Some((e.name.clone(), readable.get(&e.name)?.clone())))
            .filter(|(c, r)| c != r)
            .collect();
        (!names.is_empty()).then(|| AddrNames {
            format: NAMES_FORMAT.into(),
            map_sha256: sha256_hex(&map.to_json()),
            source_sha256: None,
            names,
        })
    }

    /// These names with the hash of the sources of the object (None: it has no provenance sidecar).
    pub fn with_source(mut self, source_sha256: Option<String>) -> AddrNames {
        self.source_sha256 = source_sha256;
        self
    }

    /// The names file of a map that has no compiler names but a source hash: no names, tied to the text of `map`.
    pub fn source_only(map: &AddrMap, source_sha256: String) -> AddrNames {
        AddrNames {
            format: NAMES_FORMAT.into(),
            map_sha256: sha256_hex(&map.to_json()),
            source_sha256: Some(source_sha256),
            names: BTreeMap::new(),
        }
    }

    pub fn to_json(&self) -> String {
        let mut s = serde_json::to_string(self).expect("address names serialise");
        s.push('\n');
        s
    }
}

impl AddrMap {
    /// The map with the compiler's names back (entry order and addresses unchanged).
    pub fn named(mut self, names: &AddrNames) -> AddrMap {
        for e in &mut self.entries {
            if let Some(n) = names.names.get(&e.name) {
                e.name = n.clone();
            }
        }
        self
    }

    /// The map file `file` as a person reads it: with the names of its sidecar when that is there and belongs to this very text. A map
    /// that holds canonical names and has no matching sidecar is returned as it is, and a line on stderr says so, once.
    pub fn read(file: &Path) -> Result<AddrMap, String> {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let map = AddrMap::parse(&text).map_err(|e| format!("{}: {e}", file.display()))?;
        if !has_canonical(&map) {
            return Ok(map);
        }
        let side = names_path(file);
        let found = side
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|t| serde_json::from_str::<AddrNames>(&t));
        match found {
            Some(Ok(n)) if n.format == NAMES_FORMAT && n.map_sha256 == sha256_hex(&text) => {
                Ok(map.named(&n))
            }
            _ => {
                static ONCE: std::sync::Once = std::sync::Once::new();
                ONCE.call_once(|| {
                    eprintln!(
                        "addrmap: no names beside {} (missing, or of another build of the map): showing the canonical names (`@` and a hash)",
                        file.display()
                    )
                });
                Ok(map)
            }
        }
    }
}
