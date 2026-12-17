//! The declaration folder of the module contract, `sdk/decl/`: one TOML file per concern, and the one loader that reads it.
//!
//! The files hold the tables of one contract (`[runtime]`, `[[import]]`, `[protocol.*]`, ...); a table lives in exactly one file, so the files add up to the
//! document the generator parses. `Decl::text` is that document. The one rule on the order: the `[[import]]` entries of `imports/<provider>.toml` are
//! interleaved in the order of the runtime's own tables (modules bind imports by name), so `imports/order.toml` (`order = ["name", ...]`) lists every import name once, in table order. Nothing else depends on the
//! order of files or tables.

use crate::chunk::chunks;
use crate::log_schema::LogSchema;
use std::collections::BTreeMap;
use std::path::Path;

/// A message for a person; patchkit converts it into its own error.
type Result<T> = std::result::Result<T, String>;

macro_rules! err {
    ($($t:tt)*) => { format!($($t)*) };
}

/// The folder, relative to the repository root.
pub const DIR: &str = "sdk/decl";
/// The folder of the `.proto` schemas (the runtime's log events), relative to the repository root.
pub const PROTO_DIR: &str = "sdk/proto";
/// The file of the declared import order, relative to `DIR`.
pub const IMPORT_ORDER: &str = "imports/order.toml";

include!(concat!(env!("OUT_DIR"), "/sdk_decl_files.rs"));

/// The files of `sdk/decl/`, by path relative to it, and the `.proto` files of `sdk/proto/`, by path relative to that.
#[derive(Clone, Debug, Default)]
pub struct Decl {
    files: BTreeMap<String, String>,
    protos: BTreeMap<String, String>,
}

impl Decl {
    /// The files below `root/sdk/decl` and `root/sdk/proto`.
    pub fn read(root: &Path) -> Result<Decl> {
        Decl::read_dir(&root.join(DIR))
    }

    /// The files below the folder `dir`, and the schemas of the folder `proto` beside it (none when there is no such folder).
    pub fn read_dir(dir: &Path) -> Result<Decl> {
        fn walk(dir: &Path, rel: &str, ext: &str, out: &mut BTreeMap<String, String>) -> Result<()> {
            let rd = std::fs::read_dir(dir).map_err(|e| err!("{}: {e}", dir.display()))?;
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                let rel = if rel.is_empty() {
                    name.clone()
                } else {
                    format!("{rel}/{name}")
                };
                let path = e.path();
                if path.is_dir() {
                    walk(&path, &rel, ext, out)?;
                } else if name.ends_with(ext) {
                    let text = std::fs::read_to_string(&path)
                        .map_err(|e| err!("{}: {e}", path.display()))?;
                    out.insert(rel, text);
                }
            }
            Ok(())
        }
        let mut files = BTreeMap::new();
        walk(dir, "", ".toml", &mut files)?;
        let mut protos = BTreeMap::new();
        let proto_dir = dir.with_file_name("proto");
        if proto_dir.is_dir() {
            walk(&proto_dir, "", ".proto", &mut protos)?;
        }
        Ok(Decl { files, protos })
    }

    /// The files this crate was built with.
    pub fn embedded() -> Decl {
        let mut d = Decl::from_files(EMBEDDED.iter().map(|(p, t)| (p.to_string(), t.to_string())));
        d.protos = EMBEDDED_PROTO.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect();
        d
    }

    pub fn from_files(files: impl IntoIterator<Item = (String, String)>) -> Decl {
        Decl {
            files: files.into_iter().collect(),
            protos: BTreeMap::new(),
        }
    }

    /// The files in path order: (path relative to `DIR`, text).
    pub fn files(&self) -> impl Iterator<Item = (&str, &str)> {
        self.files.iter().map(|(p, t)| (p.as_str(), t.as_str()))
    }

    pub fn file(&self, rel: &str) -> Option<&str> {
        self.files.get(rel).map(String::as_str)
    }

    /// The log events of `sdk/proto/dk/log/`, when there are any.
    pub fn log_schema(&self) -> Result<Option<LogSchema>> {
        LogSchema::read(&self.protos)
    }

    /// Replaces (or adds) one file.
    pub fn set(&mut self, rel: &str, text: String) {
        self.files.insert(rel.to_string(), text);
    }

    /// The contract as one TOML document: the tables of every file in path order, then the imports in the declared order, then the log
    /// kinds, enums and guard kinds of the schema in `sdk/proto/dk/log/` (the tables of `[log]` that it owns; the files hold the rest).
    pub fn text(&self) -> Result<String> {
        let mut out = String::new();
        let mut imports = vec![];
        for (path, text) in self.files() {
            if path == IMPORT_ORDER {
                continue;
            }
            for c in chunks(text) {
                if c.top() == "import" {
                    imports.push((path, c));
                } else {
                    out.push_str(&c.text);
                }
            }
        }
        let order = self.import_order()?;
        let mut slots: Vec<Option<&str>> = vec![None; order.len()];
        for (path, c) in &imports {
            let name = c
                .name()
                .ok_or_else(|| err!("{DIR}/{path}: an [[import]] has no name"))?;
            let at = order.iter().position(|n| n == name).ok_or_else(|| {
                err!("{DIR}/{path}: import {name} is not in {DIR}/{IMPORT_ORDER}")
            })?;
            if slots[at].replace(&c.text).is_some() {
                return Err(err!("{DIR}/{path}: import {name} is declared twice"));
            }
        }
        for (name, slot) in order.iter().zip(&slots) {
            match slot {
                Some(t) => out.push_str(t),
                None => {
                    return Err(err!(
                        "{DIR}/{IMPORT_ORDER}: import {name} has no [[import]] in {DIR}/imports/"
                    ));
                }
            }
        }
        if let Some(log) = self.log_schema()? {
            out.push_str(&log.toml());
        }
        Ok(out)
    }

    /// The names of `imports/order.toml`.
    fn import_order(&self) -> Result<Vec<String>> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Order {
            order: Vec<String>,
        }
        let text = self
            .file(IMPORT_ORDER)
            .ok_or_else(|| err!("{DIR}/{IMPORT_ORDER}: missing"))?;
        let o: Order = toml::from_str(text).map_err(|e| err!("{DIR}/{IMPORT_ORDER}: {e}"))?;
        for (i, n) in o.order.iter().enumerate() {
            if o.order[..i].contains(n) {
                return Err(err!("{DIR}/{IMPORT_ORDER}: {n} is listed twice"));
            }
        }
        Ok(o.order)
    }
}
