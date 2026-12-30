//! The status codes of the declaration: one code has one name across every `[<section>.status]` table, because their names end in one header
//! (`<dk/core/status.h>`) and a reader of a code cannot tell the tables apart.

use std::collections::BTreeMap;

/// The codes claimed so far, each with the name and the table that claimed it.
#[derive(Default)]
pub(crate) struct StatusCodes {
    claimed: BTreeMap<i64, (String, String)>,
}

impl StatusCodes {
    /// Claims the codes of every `[<section>.status]` table of the declaration document `doc`; a code that is claimed twice is an error.
    pub(crate) fn check(doc: &str) -> Result<(), String> {
        let doc: toml::Table = toml::from_str(doc).map_err(|e| format!("{}: {e}", crate::DIR))?;
        let mut codes = StatusCodes::default();
        for (section, value) in &doc {
            let Some(table) = value.get("status").and_then(toml::Value::as_table) else {
                continue;
            };
            let table_name = format!("[{section}.status]");
            for (name, status) in table {
                // An entry with no integer code is the reader's error, not a clash.
                if let Some(code) = status.get("code").and_then(toml::Value::as_integer) {
                    codes.claim(&table_name, name, code)?;
                }
            }
        }
        Ok(())
    }

    fn claim(&mut self, table: &str, name: &str, code: i64) -> Result<(), String> {
        let claim = (name.to_string(), table.to_string());
        match self.claimed.insert(code, claim) {
            None => Ok(()),
            Some((first, first_table)) => Err(format!(
                "status code {code} has two names: {first} in {first_table} and {name} in {table}"
            )),
        }
    }
}

#[cfg(test)]
mod tests;
