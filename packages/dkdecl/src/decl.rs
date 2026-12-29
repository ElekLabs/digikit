//! The declaration folder of the module contract, `sdk/decl/`: one TOML file per concern, and the one loader that reads it.
//!
//! The files hold the tables of one contract (`[runtime]`, `[[import]]`, `[protocol.*]`, ...); a table lives in exactly one file, so the files add up to the
//! document the generator parses. `Decl::text` is that document. The one rule on the order: the `[[import]]` entries of `imports/<provider>.toml` are
//! interleaved in the order of the runtime's own tables, the order of `ImportOrder`. Nothing else depends on the order of files or tables.

use crate::chunk::{Chunk, chunks};
use crate::import_order::ImportOrder;
use crate::log_schema::LogSchema;
use crate::status_codes::StatusCodes;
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
/// The extensions of the schema files: the `.proto` files and the id baseline of the log kinds.
const SCHEMA_EXTS: &[&str] = &[".proto", ".baseline"];
/// The file of the declared import order, relative to `DIR`.
pub const IMPORT_ORDER: &str = "imports/order.toml";

include!(concat!(env!("OUT_DIR"), "/sdk_decl_files.rs"));

/// The files of `sdk/decl/`, by path relative to it, and the schema files (`.proto` and the id baseline) of `sdk/proto/`, by path relative to that.
#[derive(Clone, Debug, Default)]
pub struct Decl {
    files: BTreeMap<String, String>,
    protos: BTreeMap<String, String>,
}

/// The files below `dir` whose names end in one of `exts`, by path relative to `dir`, added to `out`; a folder that is missing is an error.
fn walk(dir: &Path, rel: &str, exts: &[&str], out: &mut BTreeMap<String, String>) -> Result<()> {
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
            walk(&path, &rel, exts, out)?;
        } else if exts.iter().any(|e| name.ends_with(e)) {
            let text =
                std::fs::read_to_string(&path).map_err(|e| err!("{}: {e}", path.display()))?;
            out.insert(rel, text);
        }
    }
    Ok(())
}

impl Decl {
    /// The files below `root/sdk/decl` and `root/sdk/proto`.
    pub fn read(root: &Path) -> Result<Decl> {
        Decl::read_dir(&root.join(DIR), &root.join(PROTO_DIR))
    }

    /// Only the TOML files below the declaration folder `dir`, for a reader of the tables other than the log kinds (services, imports, records).
    /// The document of `text` has no `[[log.kind]]`: use `read` or `read_dir` when the kinds matter.
    pub fn read_tables(dir: &Path) -> Result<Decl> {
        let mut d = Decl::read_dir_files(dir)?;
        d.protos.clear();
        Ok(d)
    }

    /// The files below the declaration folder `dir` and the schema files below `proto_dir`; a folder that is missing is an error.
    pub fn read_dir(dir: &Path, proto_dir: &Path) -> Result<Decl> {
        let mut d = Decl::read_dir_files(dir)?;
        walk(proto_dir, "", SCHEMA_EXTS, &mut d.protos)?;
        Ok(d)
    }

    fn read_dir_files(dir: &Path) -> Result<Decl> {
        let mut files = BTreeMap::new();
        walk(dir, "", &[".toml"], &mut files)?;
        Ok(Decl {
            files,
            protos: BTreeMap::new(),
        })
    }

    /// The files this crate was built with.
    pub fn embedded() -> Decl {
        Decl::from_files(
            EMBEDDED.iter().map(|(p, t)| (p.to_string(), t.to_string())),
            EMBEDDED_PROTO
                .iter()
                .map(|(p, t)| (p.to_string(), t.to_string())),
        )
    }

    /// A folder of `files` (path relative to `DIR`) and `protos` (path relative to `PROTO_DIR`). Without protos the document has no log kinds
    /// (`[[log.kind]]` is then required in `log.toml`: the contract fails to parse, it does not lose them silently).
    pub fn from_files(
        files: impl IntoIterator<Item = (String, String)>,
        protos: impl IntoIterator<Item = (String, String)>,
    ) -> Decl {
        Decl {
            files: files.into_iter().collect(),
            protos: protos.into_iter().collect(),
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
    /// Two status names with one code are an error.
    pub fn text(&self) -> Result<String> {
        let mut out = String::new();
        let mut imports = vec![];
        for (path, c) in self.chunks() {
            if c.top() == "import" {
                imports.push((path, c));
            } else {
                out.push_str(&c.text);
            }
        }
        let order = self.order_of(&imports)?;
        let mut slots: Vec<Option<&str>> = vec![None; order.names().len()];
        for (path, c) in &imports {
            let name = c
                .name()
                .ok_or_else(|| err!("{DIR}/{path}: an [[import]] has no name"))?;
            let at = order.names().iter().position(|n| n == name);
            let at = at.expect("the order holds every declared name");
            if slots[at].replace(&c.text).is_some() {
                return Err(err!("{DIR}/{path}: import {name} is declared twice"));
            }
        }
        for (name, slot) in order.names().iter().zip(&slots) {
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
        StatusCodes::check(&out)?;
        Ok(out)
    }

    /// The text of `imports/order.toml` with the optional imports it does not list appended, when there are any: `patchkit gen` writes it, so
    /// the position of an optional import is recorded and stays.
    pub fn recorded_order(&self) -> Result<Option<String>> {
        let imports: Vec<_> = self.chunks().filter(|(_, c)| c.top() == "import").collect();
        let order = self.order_of(&imports)?;
        order.recorded(self.order_text()?)
    }

    /// The tables of every file but the import order, in path order.
    fn chunks(&self) -> impl Iterator<Item = (&str, Chunk)> {
        self.files()
            .filter(|(path, _)| *path != IMPORT_ORDER)
            .flat_map(|(path, text)| chunks(text).into_iter().map(move |c| (path, c)))
    }

    fn order_text(&self) -> Result<&str> {
        self.file(IMPORT_ORDER)
            .ok_or_else(|| err!("{DIR}/{IMPORT_ORDER}: missing"))
    }

    fn order_of(&self, imports: &[(&str, Chunk)]) -> Result<ImportOrder> {
        let declared = imports
            .iter()
            .filter_map(|(_, c)| Some((c.name()?, c.string("requires").is_some())));
        ImportOrder::new(self.order_text()?, declared)
    }
}
