//! The Firmware page's Explore tab. Each call opens the databases again, so a rebuild shows at once.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::{
    Address, CodeMap, DatabaseStatus, FirmwareIndex, Function, Location, Matches, Page, Parameter,
    Processor, Query,
};
use crate::{state_dirs::StateDirs, symbols::unique_port};

/// A release by its stock hash, and the files the user chose instead of the default ones.
#[derive(Deserialize)]
pub(crate) struct IndexSource {
    sha256: String,
    sharc: Option<PathBuf>,
    cf: Option<PathBuf>,
}

impl IndexSource {
    fn open(self, symbols: &Path) -> Result<FirmwareIndex, String> {
        let port =
            unique_port(|port| port.stock == self.sha256)?.ok_or("Unknown firmware release")?;
        Ok(FirmwareIndex::open(port, symbols, self.sharc, self.cf))
    }
}

async fn ask<T: Send + 'static>(
    dirs: tauri::State<'_, StateDirs>,
    source: IndexSource,
    question: impl FnOnce(&FirmwareIndex) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let symbols = dirs.symbols();
    tauri::async_runtime::spawn_blocking(move || question(&source.open(&symbols)?))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn firmware_index_databases(
    dirs: tauri::State<'_, StateDirs>,
    source: IndexSource,
) -> Result<Vec<DatabaseStatus>, String> {
    ask(dirs, source, |index| Ok(index.databases())).await
}

#[tauri::command]
pub(crate) async fn firmware_index_list(
    dirs: tauri::State<'_, StateDirs>,
    source: IndexSource,
    query: Query,
) -> Result<Page, String> {
    ask(dirs, source, move |index| index.list(&query)).await
}

#[tauri::command]
pub(crate) async fn firmware_index_function(
    dirs: tauri::State<'_, StateDirs>,
    source: IndexSource,
    cpu: Processor,
    entry: i64,
    via: Option<String>,
) -> Result<Option<Function>, String> {
    ask(dirs, source, move |index| {
        index.function(cpu, entry, via.as_deref())
    })
    .await
}

#[tauri::command]
pub(crate) async fn firmware_index_locate(
    dirs: tauri::State<'_, StateDirs>,
    source: IndexSource,
    addresses: Vec<Address>,
) -> Result<Vec<Location>, String> {
    ask(dirs, source, move |index| index.locate(&addresses)).await
}

#[tauri::command]
pub(crate) async fn firmware_index_parameter(
    dirs: tauri::State<'_, StateDirs>,
    source: IndexSource,
    id: String,
) -> Result<Option<Parameter>, String> {
    ask(dirs, source, move |index| index.parameter(&id)).await
}

#[tauri::command]
pub(crate) async fn firmware_index_code_map(
    dirs: tauri::State<'_, StateDirs>,
    source: IndexSource,
    cpu: Processor,
) -> Result<CodeMap, String> {
    ask(dirs, source, move |index| index.code_map(cpu)).await
}

#[tauri::command]
pub(crate) async fn firmware_index_matches(
    dirs: tauri::State<'_, StateDirs>,
    source: IndexSource,
    text: String,
) -> Result<Matches, String> {
    ask(dirs, source, move |index| index.matches(&text)).await
}
