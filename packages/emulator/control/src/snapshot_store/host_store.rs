//! The host's snapshot store as the engine sees it: the directory of the entries, the format of what they hold and the LRU bookkeeping.

use std::{
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

use digi_engine::{BootClaim, BootHold};

use super::{BootWait, SNAPSHOT_FORMAT, SnapshotStore, claim_boot_for};
use crate::snapshot_store::BootClaim as Claim;

/// Where the snapshots of a session go: an explicit directory, else `DIGI_SNAPSHOT_DIR`, else `<run_dir>/patched`.
pub struct HostStore {
    snapshot_dir: Option<PathBuf>,
    run_dir: PathBuf,
}

impl HostStore {
    pub fn new(snapshot_dir: Option<PathBuf>, run_dir: PathBuf) -> Self {
        Self {
            snapshot_dir,
            run_dir,
        }
    }
}

impl digi_engine::PairStore for HostStore {
    fn root(&self) -> PathBuf {
        self.snapshot_dir.clone().unwrap_or_else(|| {
            std::env::var_os("DIGI_SNAPSHOT_DIR")
                .map_or_else(|| self.run_dir.join("patched"), PathBuf::from)
        })
    }

    fn format(&self) -> u32 {
        SNAPSHOT_FORMAT
    }

    fn used(&self, entry: &Path) {
        SnapshotStore::used(entry);
    }

    fn evict_except(&self, keep: &Path) {
        if let Some(root) = keep.parent() {
            SnapshotStore::from_env(root).evict_except(keep);
        }
    }

    fn claim_boot(
        &self,
        fresh: bool,
        entry: &Path,
        ready: &dyn Fn() -> bool,
        cancel: &AtomicBool,
        on_wait: &dyn Fn(u64),
    ) -> BootClaim {
        match claim_boot_for(fresh, entry, BootWait::from_env(), ready, cancel, on_wait) {
            Claim::Boot(lock) => BootClaim::Boot(Box::new(lock)),
            Claim::Ready { waited } => BootClaim::Ready { waited },
            Claim::Unlocked { waited } => BootClaim::Unlocked { waited },
        }
    }
}

impl BootHold for crate::snapshot_store::BootLock {
    fn progress(&self) {
        crate::snapshot_store::BootLock::progress(self);
    }
}
