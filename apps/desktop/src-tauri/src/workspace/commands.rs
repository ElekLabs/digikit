//! Desktop dialog and controller adapters for workspaces: the Tauri commands. Each is one step of a contract (docs/design/workspace-persistence.md):
//! open and the read of a working document answer a document; `persist` and Save As answer what they wrote; the rest move blobs or keep
//! a value in memory.
mod blocking;
mod card;
mod mount;
mod open;
mod persist;
mod picker;
mod places;
mod slots;
mod tracked;

pub(crate) use card::*;
pub(crate) use mount::*;
pub(crate) use open::*;
pub(crate) use persist::*;
pub(crate) use picker::*;
pub(crate) use slots::*;
pub(crate) use tracked::*;
