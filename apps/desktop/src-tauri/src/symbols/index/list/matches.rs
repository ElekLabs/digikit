//! The functions that a text finds, all of them: what the map keeps bright. The same text finds the
//! same functions as the list does.

use serde::Serialize;

use super::{functions::Functions, terms::Terms};
use crate::symbols::index::{FirmwareIndex, sql_error};

/// The entries per processor, in their order.
#[derive(Debug, Default, Serialize)]
pub(crate) struct Matches {
    pub(crate) sharc: Vec<i64>,
    pub(crate) coldfire: Vec<i64>,
}

impl FirmwareIndex {
    /// Empty when nothing is typed.
    pub(crate) fn matches(&self, text: &str) -> Result<Matches, String> {
        let Some(terms) = Terms::new(text) else {
            return Ok(Matches::default());
        };
        let found = |database| {
            Functions::new(database, Some(&terms), false)
                .entries()
                .map_err(sql_error)
        };
        Ok(Matches {
            sharc: found(&self.sharc)?,
            coldfire: found(&self.coldfire)?,
        })
    }
}
