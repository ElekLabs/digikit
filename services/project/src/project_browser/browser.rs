//! `ProjectBrowser`: the owner of what the Project Manager shows.
use super::data_index::DataIndex;
use super::peek::PeekCache;
use crate::dkp::Image;
use crate::env::Env;
use crate::project_work::ScanResult;

/// The index of the slots that have a file, and the summary of the project asked for last. It reads the current project when it is asked, and learns from the work what happened to
/// the files of the store (`listed`, `file_changed`, `peeked`, `gave_up`); it owns no queue: the calls say which slot's file must be read (`Reply`). All zero is the initial state.
pub struct ProjectBrowser {
    pub(super) index: DataIndex,
    pub(super) peek: PeekCache,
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
