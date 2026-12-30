//! `PlatformTables`: the `[[table]]` entries of the platform modules (`runtime/platform/*/module.toml`), as read from the repository. It is what `patchkit gen`
//! writes [`crate::resource::IMAGE_TABLES`] from and checks the services against, so that a new table and its resource are accepted in one run.

use crate::error::*;
use crate::resource::image_table::ImageTable;
use std::path::Path;

/// One `[[table]]`: the module that declares it and its fields.
#[derive(Clone, Debug)]
pub struct TableDoc {
    module: String,
    fields: toml::Table,
}

impl TableDoc {
    pub fn module(&self) -> &str {
        &self.module
    }

    pub fn fields(&self) -> &toml::Table {
        &self.fields
    }

    fn text(&self, key: &str) -> Result<&str> {
        self.fields
            .get(key)
            .and_then(|v| v.as_str())
            .ok_or_else(|| err!("{}: [[table]] needs `{key}`", self.module))
    }
}

/// The tables of every platform module, in folder order.
#[derive(Clone, Debug, Default)]
pub struct PlatformTables {
    docs: Vec<TableDoc>,
}

impl PlatformTables {
    /// The tables under `root/runtime/platform`; a repository without the folder has none.
    pub fn read(root: &Path) -> Result<PlatformTables> {
        let mut folders: Vec<_> = std::fs::read_dir(root.join("runtime/platform"))
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .collect();
        folders.sort();
        let mut out = PlatformTables::default();
        for folder in folders {
            let path = folder.join("module.toml");
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            out.add(&path.display().to_string(), &text)?;
        }
        Ok(out)
    }

    /// Adds the tables of the module manifest `text`, read from `path` (for messages).
    pub fn add(&mut self, path: &str, text: &str) -> Result<()> {
        let doc: toml::Table = toml::from_str(text).map_err(|e| err!("{path}: {e}"))?;
        let module = doc
            .get("module")
            .and_then(|m| m.get("id"))
            .and_then(|i| i.as_str())
            .unwrap_or("")
            .to_string();
        for t in doc
            .get("table")
            .and_then(|t| t.as_array())
            .into_iter()
            .flatten()
        {
            let fields = t
                .as_table()
                .ok_or_else(|| err!("{path}: [[table]] is a table"))?;
            self.docs.push(TableDoc {
                module: module.clone(),
                fields: fields.clone(),
            });
        }
        Ok(())
    }

    pub fn docs(&self) -> &[TableDoc] {
        &self.docs
    }

    /// One [`ImageTable`] for each table and device; a `[[table]]` with no `devices` is on each of `runtime`. A table whose name is a number of a device
    /// (`page_rows`, `lfo_waves`) is one number in two places unless that number sizes it, one row each: anything else is an error.
    pub fn image_tables<'a>(
        &'a self,
        runtime: &'a [String],
        is_number: &dyn Fn(&str) -> bool,
    ) -> Result<Vec<ImageTable<'a>>> {
        let mut out = vec![];
        for doc in &self.docs {
            let (name, limit) = (doc.text("name")?, doc.text("limit")?);
            let per = match doc.fields.get("per") {
                None => 1,
                Some(v) => v
                    .as_integer()
                    .and_then(|n| u64::try_from(n).ok())
                    .ok_or_else(|| err!("{}: table {name}: `per` is a number", doc.module))?,
            };
            if is_number(name) && (limit != name || per != 1) {
                return Err(err!(
                    "{}: table {name} is in two places: `{name}` is also a number of the devices, so the table must be sized by it (`limit = \"{name}\"`, per 1), not by `{limit}` per {per}",
                    doc.module
                ));
            }
            let devices: Vec<&'a str> = match doc.fields.get("devices").and_then(|d| d.as_array()) {
                Some(d) if !d.is_empty() => d.iter().filter_map(|v| v.as_str()).collect(),
                _ => runtime.iter().map(String::as_str).collect(),
            };
            out.extend(
                devices
                    .into_iter()
                    .map(|device| ImageTable::new(name, device, limit, per)),
            );
        }
        out.sort_by_key(|t| (t.name(), t.device()));
        out.dedup();
        Ok(out)
    }
}
