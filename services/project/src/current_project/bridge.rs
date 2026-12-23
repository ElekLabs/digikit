//! The bridge of the current project: the copy of the file it was loaded from, under the live stamp the load gave. It exists only while its project is current.
use crate::current_project::*;
use crate::env::Env;
use crate::store_name::Path;

/// The file the bridge write made: its second name and the live stamp it carries.
#[derive(Clone, Copy)]
pub struct BridgeFile {
    pub path: Path,
    pub stamp: u32,
}

/// Where the current project's bridge is.
#[derive(Clone, Copy)]
#[repr(u8)] // zero first: the service is a bss static
pub(super) enum BridgeState {
    /// None, and none is wanted: the project has no file, its file carries the live stamp, or the bridge was started.
    Idle,
    /// The project was loaded from a file: a copy under the live stamp is to be written once nothing else waits.
    Wanted,
    /// The write ended well.
    Written(BridgeFile),
}

impl CurrentProject {
    /// Is the copy of the loaded file wanted and not started?
    pub fn bridge_wanted(&self) -> bool {
        matches!(self.bridge, BridgeState::Wanted)
    }

    /// The write of the copy starts (or there is nothing to copy): it is asked for no more, so a failed write is not repeated until the next load.
    pub fn bridge_started(&mut self) {
        self.bridge = BridgeState::Idle;
    }

    /// The write of `file` ended well for the project of `slot`.
    pub fn bridge_written(&mut self, slot: u32, file: BridgeFile) {
        if self.slot().index() == Some(slot) {
            self.bridge = BridgeState::Written(file);
        }
    }

    /// The path of the bridge that goes when this project stops being current, unless it is the one file the slot's record matches: after a stock save whose write failed the slot has
    /// the live stamp and only the bridge carries it, so it stays and the next load of the slot takes it as the file.
    pub fn stale_bridge<E: Env + ?Sized>(&self, env: &E) -> Option<Path> {
        let (BridgeState::Written(file), Some(slot)) = (self.bridge, self.slot().index()) else {
            return None;
        };
        match env.slot_record(slot) {
            Some(record) if record.stamp == file.stamp => None,
            _ => Some(file.path),
        }
    }
}
