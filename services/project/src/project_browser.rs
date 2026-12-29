//! What the Project Manager reads: the list of the firmware's projects (`dk_project_list`) and the summary of one project (`dk_project_get`). UI task only.
//!
//! - [`ProjectBrowser`] (here): the owner of the index and the peek cache; [`Reply`] (`reply.rs`) is what a call answers.
//! - [`ProjectEntry`] (`entry.rs`): one row of the list: slot, name, and the flags current, has data, data not known yet.
//! - `DataIndex` (`data_index.rs`): the slots that have a `.dkp`, from one listing of `projects/` after the start and from the work that changes files.
//! - [`ProjectSummary`] (`summary.rs`): the header and module list of one project, with the number of settings each module has.
//! - `PeekCache` (`peek.rs`): the summary of the slot asked for last. `get` and `settings` answer for the current project from its live image; `read` and the other slots are read by a scan in the queue (`Work::Peek`)
//!   when the stage is idle.
//!
//! - [`ProjectSetting`] (`setting.rs`): one saved setting of a module and the page reader over an image. The read of another project's file keeps one page of it (`peek.rs`).
//!
//! The calls are `list`, `get`, `modules` (the module list past the summary's first page), `settings` and `read` (the raw file bytes) of [`ProjectBrowser`] (`list.rs`, `get.rs`, `modules.rs`, `settings.rs`, `read.rs`).
//!
//! `ProjectBrowser`: the owner of what the Project Manager shows.
mod data_index;
mod entry;
mod get;
mod list;
mod modules;
mod peek;
mod read;
mod reply;
mod request;
mod setting;
mod settings;
mod summary;
pub use entry::{ProjectEntry, ENTRY_CURRENT, ENTRY_DATA, ENTRY_UNKNOWN};
pub use peek::{PAGE_MAX, PEEK_RETRY_MS, RAW_MAX};
pub use reply::Reply;
pub use request::{ReadRequest, SettingsRequest};
pub use setting::ProjectSetting;
pub use summary::{ProjectModule, ProjectSummary, MODULE_LOADED, MODULE_UNKNOWN};

use crate::dkp::Image;
use crate::env::Env;
use crate::project_work::ScanResult;
use data_index::DataIndex;
use peek::PeekCache;

/// The index of the slots that have a file, and the summary of the project asked for last. It reads the current project when it is asked, and learns from the work what happened to
/// the files of the store (`listed`, `file_changed`, `peeked`, `gave_up`); it owns no queue: the calls say which slot's file must be read (`Reply`). All zero is the initial state.
pub struct ProjectBrowser {
    index: DataIndex,
    peek: PeekCache,
}

impl ProjectBrowser {
    pub const fn new() -> ProjectBrowser {
        ProjectBrowser {
            index: DataIndex::new(),
            peek: PeekCache::new(),
        }
    }

    /// The listing of the whole folder ended: these slots have a file.
    pub fn listed(&mut self, found: [u8; 16]) {
        self.index.replace(found);
    }

    /// A piece of work found out that `slot` has a file or has none: the kept summary of it is stale.
    pub fn file_changed(&mut self, slot: u32, has_file: bool) {
        self.index.set(slot, has_file);
        self.peek.forget(slot);
    }

    /// The scan for a read of another project ended: keep what it asked for. A busy store while the file is read is a give-up, asked again later.
    pub fn peeked<E: Env + ?Sized>(
        &mut self,
        env: &mut E,
        buffer: &mut Image,
        result: &ScanResult,
    ) {
        if self.peek.finish(env, buffer, result).is_err() {
            self.peek.give_up(env.now_ms());
        }
    }

    /// The scan for a read of another project was refused or failed: the next call asks again after a while.
    pub fn gave_up(&mut self, now: u32) {
        self.peek.give_up(now);
    }
}

impl Default for ProjectBrowser {
    fn default() -> Self {
        Self::new()
    }
}
