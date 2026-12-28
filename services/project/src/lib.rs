//! `project` service: the digikit data of one Elektron project, in a `.dkp` file of the store (docs/design/digikit-project.md, docs/design/project-structure.md).
//!
//! A crate of its own, linked into the service file (`dks/`). It reaches the store, the firmware's project list and the log only through [`Env`] and [`Files`], so the host tests run
//! the whole flow over fakes. Layout: [`dkp`] (the file format over the record codec `dkrt_sdk::settings`, the RAM image and the project scope's `get`, `put` and `remove`),
//! [`store_name`] (the file names of the store from the stock project names), `current_project` (the open project: its data, its file, what is unsaved), `record_part` (the registered part of another service and the calls due to it), `project_work` (what is to be
//! done on the card: the queue, the listing, the plan, the tasks, the write job), `module_restore` (loading a project's modules after a switch), `project_browser` (what the Project
//! Manager shows), `carry` (the bytes a reload carries), `env` (what the service reaches outside itself), [`project`] (the owner: the pass, start, stop and the carry), `tests/` (host tests).
//!
//! [`ProjectService`] is the owner of the service (its parts and the host state of the service file, `Provider`); the file's cell holds the one instance.
//!
//! The five stock hooks only record into [`HookRecord`]; everything else happens in the file's tick, in the UI task.
#![no_std]
#[cfg(test)]
extern crate std;
mod bytes_equal;
mod carry;
mod current_project;
pub mod dkp;
mod env;
mod listing_layout;
mod live_watch;
mod module_restore;
mod open_project;
mod project;
mod project_browser;
mod project_work;
mod record_part;
mod removal_scope;
pub mod store_name;

pub use env::{
    Env, Event, Files, ListPoll, ListRow, LiveJob, LoadedModule, ModuleId, ModulePath,
    ModuleWarning, SlotRecord, ID_MAX,
};
pub use listing_layout::ListingLayout;
pub use module_restore::{CARD_TRIES_MAX, CARD_WAIT_MS, PLAY_WAIT_MS};
pub use open_project::{Change, OpenProject, Pair};
pub use project::{
    Host, ProjectService, CARRY_MAX, CARRY_VERSION, ST_DEFERRED, ST_DIRTY, ST_FILE, ST_IGNORED,
};
pub use project_browser::{
    ProjectEntry, ProjectModule, ProjectSetting, ProjectSummary, ReadRequest, SettingsRequest,
    ENTRY_CURRENT, ENTRY_DATA, ENTRY_UNKNOWN, MODULE_LOADED, MODULE_UNKNOWN, PAGE_MAX,
    PEEK_RETRY_MS, RAW_MAX,
};
pub use project_work::{
    HookRecord, JobPoll, JobSpec, Pending, StoreJob, BUSY_RERUNS, FIRST_RETRY_MS, INDEX_RETRY_MS,
    IO_MORE, RETRY_MS,
};
pub use record_part::{PartCall, PART_BEFORE_FREEZE, PART_INSTALLED};
