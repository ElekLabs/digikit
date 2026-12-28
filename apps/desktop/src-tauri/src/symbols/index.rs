//! Read-only questions about one firmware release, answered from the reader views of its databases
//! (tools/firmware/reader_views.py). Nothing here reads an inner table.

pub(crate) mod commands;
mod function;
mod parameter;
mod path;
mod responds;
mod search;
mod source;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub(crate) use function::Function;
pub(crate) use parameter::Parameter;
pub(crate) use search::{Query, Results};
pub(crate) use source::Database;

use source::Source;

use super::PortFingerprint;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Processor {
    Sharc,
    Coldfire,
}

/// A function as a list or a link names it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FunctionRef {
    pub(crate) cpu: Processor,
    pub(crate) entry: i64,
    pub(crate) name: Option<String>,
    pub(crate) name_source: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ParameterRef {
    pub(crate) id: String,
    pub(crate) page: String,
    pub(crate) name: String,
    pub(crate) scope: String,
}

/// The two databases of a release, each ready or with the reason why not.
pub(crate) struct FirmwareIndex {
    sharc: Source,
    coldfire: Source,
}

impl FirmwareIndex {
    /// The release's files under `symbols`, or the ones the user chose instead.
    pub(crate) fn open(
        port: &PortFingerprint,
        symbols: &Path,
        sharc: Option<PathBuf>,
        coldfire: Option<PathBuf>,
    ) -> Self {
        let dir = symbols.join(port.id);
        let source = |cpu, chosen: Option<PathBuf>, file: &str| {
            Source::open(port, cpu, chosen, dir.join(file))
        };
        Self {
            sharc: source(Processor::Sharc, sharc, "dsp/firmware.sqlite"),
            coldfire: source(Processor::Coldfire, coldfire, "main/firmware.sqlite"),
        }
    }

    pub(crate) fn databases(&self) -> Vec<Database> {
        [&self.sharc, &self.coldfire]
            .map(|source| source.database().clone())
            .into()
    }

    fn source(&self, cpu: Processor) -> &Source {
        match cpu {
            Processor::Sharc => &self.sharc,
            Processor::Coldfire => &self.coldfire,
        }
    }
}

fn sql_error(error: rusqlite::Error) -> String {
    format!("firmware database: {error}")
}
