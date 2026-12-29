//! Read-only questions about one firmware release, answered from the reader views of its databases
//! (tools/firmware/reader_views.py). Nothing here reads an inner table.

mod code_map;
pub(crate) mod commands;
mod function;
mod function_ref;
mod gap;
mod list;
mod locate;
mod pair;
mod parameter;
mod parameter_path;
mod parameter_ref;
mod release;
mod release_database;
mod response;
mod short_name;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub(crate) use code_map::CodeMap;
pub(crate) use function::Function;
pub(crate) use function_ref::FunctionRef;
pub(crate) use list::{Matches, Page, Query};
pub(crate) use locate::{Address, Location};
pub(crate) use parameter::Parameter;
pub(crate) use parameter_ref::ParameterRef;
pub(crate) use release_database::DatabaseStatus;

use release_database::ReleaseDatabase;

use super::PortFingerprint;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Processor {
    Sharc,
    Coldfire,
}

/// The two databases of a release, each ready or with the reason why not.
pub(crate) struct FirmwareIndex {
    sharc: ReleaseDatabase,
    coldfire: ReleaseDatabase,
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
            ReleaseDatabase::open(port, cpu, chosen, dir.join(file))
        };
        Self {
            sharc: source(Processor::Sharc, sharc, "dsp/firmware.sqlite"),
            coldfire: source(Processor::Coldfire, coldfire, "main/firmware.sqlite"),
        }
    }

    pub(crate) fn databases(&self) -> Vec<DatabaseStatus> {
        [&self.sharc, &self.coldfire]
            .map(|database| database.status().clone())
            .into()
    }

    fn database(&self, cpu: Processor) -> &ReleaseDatabase {
        match cpu {
            Processor::Sharc => &self.sharc,
            Processor::Coldfire => &self.coldfire,
        }
    }
}

fn sql_error(error: rusqlite::Error) -> String {
    format!("firmware database: {error}")
}
