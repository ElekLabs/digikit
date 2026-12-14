//! The module store as a folder, kept up to date while the emulator runs (`plusdrive_format::mirror`): the state the controller
//! keeps for it. A write to the card starts a quiet period; when it has run out without another write (the guest's upload is over) the
//! store is mirrored to `<folder>/digikit/`. `card.sync` does it at once. The folder is a plus_drive folder (`--mirror-dir`: the
//! launcher gives `plus_drive/<device>/`).

use std::{
    collections::BTreeSet,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use plusdrive_format::mirror::MirrorReport;
use serde_json::{Value, json};

/// The emulated time (milliseconds) without a card write after which the store is mirrored. Emulated, not wall: a loaded host that
/// runs the guest slowly neither mirrors in the middle of an upload nor lets a test step past the moment the change is waiting.
pub const QUIET_MS: u64 = 2000;

pub struct Mirror {
    pub dir: PathBuf,
    /// The store paths this session has seen on the card (see `plusdrive_format::mirror`).
    pub seen: BTreeSet<String>,
    /// The card's write count at the last look, and the one the last mirror pass covered.
    writes: u64,
    synced_writes: u64,
    quiet_since: Option<u64>,
    /// The last pass did not read the store: while the guest stands still it would read the same, so wait for it to run.
    retry_when_running: bool,
    /// A hold (`card.mirror_hold`): no pass on its own until released. A flush at the end of a session and `card.sync` still run.
    held: bool,
    last_sync_ms: Option<u64>,
    last: Value,
    error: Option<String>,
}

impl Mirror {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            seen: BTreeSet::new(),
            writes: 0,
            synced_writes: 0,
            quiet_since: None,
            retry_when_running: false,
            held: false,
            last_sync_ms: None,
            last: Value::Null,
            error: None,
        }
    }

    /// A new runtime (a load, a soft reset) with a card whose store holds `seen` and that has taken `writes` write commands.
    pub fn reset(&mut self, seen: BTreeSet<String>, writes: u64) {
        self.seen = seen;
        self.writes = writes;
        self.synced_writes = writes;
        self.quiet_since = None;
        self.retry_when_running = false;
    }

    /// The card's write count now: a change starts (or restarts) the quiet period. A clock that went back (a new runtime counts from
    /// zero) restarts a period begun on the old one.
    pub fn note_writes(&mut self, writes: u64, now_ms: u64) {
        if writes != self.writes {
            self.writes = writes;
            self.quiet_since = Some(now_ms);
            self.retry_when_running = false;
        } else if self.quiet_since.is_some_and(|t| t > now_ms) {
            self.quiet_since = Some(now_ms);
        }
    }

    /// Hold the mirror's own passes (a test that must see the waiting state), or release them.
    pub fn hold(&mut self, held: bool) {
        self.held = held;
    }

    /// A change is waiting for its quiet period.
    pub fn pending(&self) -> bool {
        self.quiet_since.is_some()
    }

    /// Time to mirror: the quiet period has run out while the guest runs, or the guest stands still (paused, or not running: the
    /// emulated clock does not move, and it cannot write any more), so nothing is gained by waiting.
    pub fn due(&self, now_ms: u64, running: bool) -> bool {
        let Some(t) = self.quiet_since else {
            return false;
        };
        if self.held {
            return false;
        }
        if running {
            now_ms.saturating_sub(t) >= QUIET_MS
        } else {
            !self.retry_when_running
        }
    }

    /// Record the outcome of a pass. A store that did not read (the guest is in the middle of an upload) is tried again after another
    /// quiet period.
    pub fn done(&mut self, outcome: Result<MirrorReport, String>, now_ms: u64) {
        match outcome {
            Ok(report) => {
                self.synced_writes = self.writes;
                self.quiet_since = None;
                self.retry_when_running = false;
                self.last_sync_ms = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .ok()
                    .map(|d| d.as_millis() as u64);
                self.error = report.issues.first().cloned();
                self.last = json!({
                    "added": report.added, "replaced": report.replaced, "removed": report.removed,
                    "unchanged": report.unchanged, "issues": report.issues,
                });
            }
            Err(e) => {
                self.error = Some(e);
                self.quiet_since = Some(now_ms);
                self.retry_when_running = true;
            }
        }
    }

    /// Writes since the last pass: a synced folder is not behind the card.
    pub fn behind(&self) -> bool {
        self.writes != self.synced_writes
    }

    pub fn status(&self, files: Vec<plusdrive_format::mirror::FolderFile>) -> Value {
        json!({
            "folder": self.dir.display().to_string(),
            "continuous": true,
            "files": files.iter().map(|f| json!({"path": f.path, "bytes": f.bytes, "hash": f.hash})).collect::<Vec<_>>(),
            "last_sync": self.last_sync_ms,
            "last": self.last,
            "behind": self.behind(),
            "error": self.error,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_write_starts_the_quiet_period_and_the_next_write_restarts_it() {
        let t0 = 10_000u64;
        let mut m = Mirror::new("f".into());
        m.reset(BTreeSet::new(), 5);
        assert!(!m.pending() && !m.behind());
        m.note_writes(5, t0); // no new write
        assert!(!m.pending());
        m.note_writes(6, t0);
        assert!(m.pending() && m.behind() && !m.due(t0, true));
        assert!(!m.due(t0 + QUIET_MS - 1, true));
        m.note_writes(7, t0 + 1000); // another write: the period starts over
        assert!(!m.due(t0 + QUIET_MS, true));
        assert!(m.due(t0 + 1000 + QUIET_MS, true));
        m.done(Ok(MirrorReport::default()), t0 + 4000);
        assert!(!m.pending() && !m.behind());
        assert!(m.status(vec![])["last_sync"].is_u64());
    }

    #[test]
    fn a_store_that_did_not_read_is_tried_again_after_another_quiet_period() {
        let t0 = 10_000u64;
        let mut m = Mirror::new("f".into());
        m.reset(BTreeSet::new(), 0);
        m.note_writes(1, t0);
        m.done(Err("module store: table checksum".into()), t0 + QUIET_MS);
        assert!(m.pending() && m.behind());
        assert!(!m.due(t0 + QUIET_MS, true));
        assert!(m.due(t0 + QUIET_MS + QUIET_MS, true));
        assert_eq!(m.status(vec![])["error"], "module store: table checksum");
    }

    #[test]
    fn a_standing_emulator_mirrors_at_once_and_a_running_one_waits() {
        let t0 = 10_000u64;
        let mut m = Mirror::new("f".into());
        m.reset(BTreeSet::new(), 0);
        assert!(!m.due(t0, false)); // nothing pending
        m.note_writes(1, t0);
        assert!(!m.due(t0 + QUIET_MS - 1, true));
        assert!(m.due(t0 + QUIET_MS, true));
        assert!(m.due(t0, false)); // paused, the period is moot
        // A store that did not read is not read again while the clock stands still.
        m.done(Err("module store: table checksum".into()), t0);
        assert!(!m.due(t0, false));
        assert!(m.due(t0 + QUIET_MS, true));
        m.note_writes(2, t0 + QUIET_MS);
        assert!(m.due(t0 + QUIET_MS, false));
    }

    #[test]
    fn a_clock_that_went_back_restarts_the_period() {
        let mut m = Mirror::new("f".into());
        m.reset(BTreeSet::new(), 0);
        m.note_writes(1, 50_000);
        m.done(Err("x".into()), 90_000); // stamped on the old runtime's clock
        m.note_writes(1, 100); // soft reset: the clock counts from zero
        assert!(!m.due(100 + QUIET_MS - 1, true));
        assert!(m.due(100 + QUIET_MS, true));
    }

    #[test]
    fn a_hold_keeps_the_mirror_waiting_until_it_is_released() {
        let t0 = 10_000u64;
        let mut m = Mirror::new("f".into());
        m.reset(BTreeSet::new(), 0);
        m.hold(true);
        m.note_writes(1, t0);
        assert!(m.pending() && !m.due(t0, false) && !m.due(t0 + 10 * QUIET_MS, true));
        m.hold(false);
        assert!(m.due(t0, false));
    }
}
