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

/// A pass whose host writes failed (a full disk, a locked folder) is tried again after this wall time, doubling per failure up to
/// [`HOST_RETRY_MAX_MS`], for at most [`HOST_RETRY_TRIES`] passes in a row. Wall time, not emulated: it is host IO, and the guest
/// standing still does not change it.
pub const HOST_RETRY_MS: u64 = 1000;
pub const HOST_RETRY_MAX_MS: u64 = 30_000;
pub const HOST_RETRY_TRIES: u32 = 8;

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
    /// Host writes failed in the last passes: how many in a row, and the wall time (ms) of the next try.
    host_failures: u32,
    host_retry_at: Option<u64>,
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
            host_failures: 0,
            host_retry_at: None,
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
        self.held = false;
        self.host_failures = 0;
        self.host_retry_at = None;
    }

    /// The card's write count now: a change starts (or restarts) the quiet period. A clock that went back (a new runtime counts from
    /// zero) restarts a period begun on the old one.
    pub fn note_writes(&mut self, writes: u64, now_ms: u64) {
        if writes != self.writes {
            self.writes = writes;
            self.quiet_since = Some(now_ms);
            self.retry_when_running = false;
            self.host_failures = 0;
            self.host_retry_at = None;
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
    /// `wall_ms` is the host clock, for the retry of a failed host write.
    pub fn due(&self, now_ms: u64, running: bool, wall_ms: u64) -> bool {
        let Some(t) = self.quiet_since else {
            return false;
        };
        if self.held {
            return false;
        }
        if let Some(at) = self.host_retry_at {
            return wall_ms >= at;
        }
        if running {
            now_ms.saturating_sub(t) >= QUIET_MS
        } else {
            !self.retry_when_running
        }
    }

    /// Record the outcome of a pass. A store that did not read (the guest is in the middle of an upload) is tried again after another
    /// quiet period.
    /// A pass that read the store but could not write to the folder (`issues`) is tried again on a bounded wall-time backoff, paused
    /// or not.
    pub fn done(&mut self, outcome: Result<MirrorReport, String>, now_ms: u64, wall_ms: u64) {
        match outcome {
            Ok(report)
                if !report.issues.is_empty() && self.host_failures + 1 < HOST_RETRY_TRIES =>
            {
                let wait = (HOST_RETRY_MS << self.host_failures.min(16)).min(HOST_RETRY_MAX_MS);
                self.host_failures += 1;
                self.host_retry_at = Some(wall_ms + wait);
                self.retry_when_running = false;
                self.quiet_since.get_or_insert(now_ms);
                self.error = report.issues.first().cloned();
            }
            Ok(report) => {
                self.host_failures = 0;
                self.host_retry_at = None;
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
                self.host_failures = 0;
                self.host_retry_at = None;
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
        assert!(m.pending() && m.behind() && !m.due(t0, true, 0));
        assert!(!m.due(t0 + QUIET_MS - 1, true, 0));
        m.note_writes(7, t0 + 1000); // another write: the period starts over
        assert!(!m.due(t0 + QUIET_MS, true, 0));
        assert!(m.due(t0 + 1000 + QUIET_MS, true, 0));
        m.done(Ok(MirrorReport::default()), t0 + 4000, 0);
        assert!(!m.pending() && !m.behind());
        assert!(m.status(vec![])["last_sync"].is_u64());
    }

    #[test]
    fn a_store_that_did_not_read_is_tried_again_after_another_quiet_period() {
        let t0 = 10_000u64;
        let mut m = Mirror::new("f".into());
        m.reset(BTreeSet::new(), 0);
        m.note_writes(1, t0);
        m.done(Err("module store: table checksum".into()), t0 + QUIET_MS, 0);
        assert!(m.pending() && m.behind());
        assert!(!m.due(t0 + QUIET_MS, true, 0));
        assert!(m.due(t0 + QUIET_MS + QUIET_MS, true, 0));
        assert_eq!(m.status(vec![])["error"], "module store: table checksum");
    }

    #[test]
    fn a_standing_emulator_mirrors_at_once_and_a_running_one_waits() {
        let t0 = 10_000u64;
        let mut m = Mirror::new("f".into());
        m.reset(BTreeSet::new(), 0);
        assert!(!m.due(t0, false, 0)); // nothing pending
        m.note_writes(1, t0);
        assert!(!m.due(t0 + QUIET_MS - 1, true, 0));
        assert!(m.due(t0 + QUIET_MS, true, 0));
        assert!(m.due(t0, false, 0)); // paused, the period is moot
        // A store that did not read is not read again while the clock stands still.
        m.done(Err("module store: table checksum".into()), t0, 0);
        assert!(!m.due(t0, false, 0));
        assert!(m.due(t0 + QUIET_MS, true, 0));
        m.note_writes(2, t0 + QUIET_MS);
        assert!(m.due(t0 + QUIET_MS, false, 0));
    }

    #[test]
    fn a_clock_that_went_back_restarts_the_period() {
        let mut m = Mirror::new("f".into());
        m.reset(BTreeSet::new(), 0);
        m.note_writes(1, 50_000);
        m.done(Err("x".into()), 90_000, 0); // stamped on the old runtime's clock
        m.note_writes(1, 100); // soft reset: the clock counts from zero
        assert!(!m.due(100 + QUIET_MS - 1, true, 0));
        assert!(m.due(100 + QUIET_MS, true, 0));
    }

    #[test]
    fn a_hold_keeps_the_mirror_waiting_until_it_is_released() {
        let t0 = 10_000u64;
        let mut m = Mirror::new("f".into());
        m.reset(BTreeSet::new(), 0);
        m.hold(true);
        m.note_writes(1, t0);
        assert!(m.pending() && !m.due(t0, false, 0) && !m.due(t0 + 10 * QUIET_MS, true, 0));
        m.hold(false);
        assert!(m.due(t0, false, 0));
    }

    fn issue() -> Result<MirrorReport, String> {
        Ok(MirrorReport {
            issues: vec!["write: disk full".into()],
            ..Default::default()
        })
    }

    #[test]
    fn a_reset_clears_the_hold() {
        let mut m = Mirror::new("f".into());
        m.reset(BTreeSet::new(), 0);
        m.hold(true);
        m.reset(BTreeSet::new(), 0);
        m.note_writes(1, 100);
        assert!(m.due(100, false, 0));
    }

    #[test]
    fn a_failed_host_write_retries_while_paused_on_a_growing_wall_backoff() {
        let t0 = 10_000u64;
        let mut m = Mirror::new("f".into());
        m.reset(BTreeSet::new(), 0);
        m.note_writes(1, t0);
        assert!(m.due(t0, false, 5_000));
        m.done(issue(), t0, 5_000);
        assert!(m.pending() && m.behind());
        assert!(!m.due(t0, false, 5_000 + HOST_RETRY_MS - 1)); // paused: the emulated clock stands still
        assert!(m.due(t0, false, 5_000 + HOST_RETRY_MS));
        m.done(issue(), t0, 7_000);
        assert!(!m.due(t0, false, 7_000 + 2 * HOST_RETRY_MS - 1)); // doubled
        assert!(m.due(t0, false, 7_000 + 2 * HOST_RETRY_MS));
        m.done(Ok(MirrorReport::default()), t0, 9_000);
        assert!(!m.pending() && !m.behind());
    }

    #[test]
    fn the_host_retries_are_bounded_and_a_hold_stops_them() {
        let mut m = Mirror::new("f".into());
        m.reset(BTreeSet::new(), 0);
        m.note_writes(1, 0);
        let mut wall = 0;
        for _ in 0..HOST_RETRY_TRIES - 1 {
            m.done(issue(), 0, wall);
            assert!(m.pending());
            wall += HOST_RETRY_MAX_MS;
            assert!(m.due(0, false, wall));
        }
        m.hold(true);
        assert!(!m.due(0, false, wall));
        m.hold(false);
        m.done(issue(), 0, wall); // the last try: given up, the error stays
        assert!(!m.pending());
        assert_eq!(m.status(vec![])["last_sync"].is_u64(), true);
        assert_eq!(m.status(vec![])["error"], "write: disk full");
    }
}
