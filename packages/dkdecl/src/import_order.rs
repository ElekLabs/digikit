//! The order of the import tables. `imports/order.toml` lists the order as far as it is recorded; an import it does not list follows, by name.
//!
//! A module names its imports in its header and the loader binds them by name, so for most imports the place is free: a new one needs no line
//! in `order.toml`, and two branches that each add one merge without a conflict. The exception is an optional import (`requires`): the
//! resident core gives these to the system package by position, so `patchkit gen` records each new one at the end of the list.

use crate::decl::{DIR, IMPORT_ORDER};

/// The effective order of the import names.
pub struct ImportOrder {
    names: Vec<String>,
    /// The optional imports that `order.toml` does not list, by name.
    unrecorded: Vec<String>,
}

impl ImportOrder {
    /// The order of `declared` (name, whether the import is optional) behind the list of `text`, the contents of `order.toml`.
    pub fn new<'a>(
        text: &str,
        declared: impl IntoIterator<Item = (&'a str, bool)>,
    ) -> Result<ImportOrder, String> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Order {
            order: Vec<String>,
        }
        let o: Order = toml::from_str(text).map_err(|e| format!("{DIR}/{IMPORT_ORDER}: {e}"))?;
        for (i, n) in o.order.iter().enumerate() {
            if o.order[..i].contains(n) {
                return Err(format!("{DIR}/{IMPORT_ORDER}: {n} is listed twice"));
            }
        }
        let mut rest: Vec<(&str, bool)> = declared
            .into_iter()
            .filter(|(name, _)| !o.order.iter().any(|n| n == name))
            .collect();
        rest.sort_unstable();
        // a name declared twice is one place here; `Decl::text` refuses it
        rest.dedup_by_key(|(name, _)| *name);
        let unrecorded = rest
            .iter()
            .filter(|(_, optional)| *optional)
            .map(|(name, _)| name.to_string())
            .collect();
        let mut names = o.order;
        names.extend(rest.iter().map(|(name, _)| name.to_string()));
        Ok(ImportOrder { names, unrecorded })
    }

    /// Every name, in table order.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// `text` (of `order.toml`) with the unrecorded optional imports appended to its list; None when every optional import is listed.
    pub fn recorded(&self, text: &str) -> Result<Option<String>, String> {
        if self.unrecorded.is_empty() {
            return Ok(None);
        }
        let end = text
            .rfind(']')
            .ok_or_else(|| format!("{DIR}/{IMPORT_ORDER}: the list has no end"))?;
        let added: String = self
            .unrecorded
            .iter()
            .map(|n| format!("    {n:?},\n"))
            .collect();
        Ok(Some(format!("{}{added}{}", &text[..end], &text[end..])))
    }
}

#[cfg(test)]
mod tests;
