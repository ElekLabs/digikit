//! Workbench workspaces: blobs named by hash, one document that names them, and one write (`persist`) that replaces it atomically
//! (docs/design/workspace-persistence.md). The page owns the live document; this side stores and reads files.
mod add_emulator;
pub(crate) mod atomic;
mod blob;
mod bundle;
mod capture;
mod commands;
mod create;
mod document;
mod dsp;
mod export_card;
mod gzip;
mod location;
mod mount;
mod persist;
mod prepared;
mod quit;
mod replace_card;
mod resume;
mod save;
mod save_as;
mod settle;
mod source;
mod sparse;
mod store_path;
mod unsaved;
mod working;
mod working_card;
mod written;
pub(crate) use commands::*;
pub(crate) use quit::*;

#[cfg(test)]
mod tests;
