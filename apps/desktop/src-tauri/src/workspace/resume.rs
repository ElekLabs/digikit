//! What a workspace keeps of a checkpoint of the running pair, and when it is still good.
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

/// What the controller's `checkpoint` answers for the pair it saved: the token, the MAIN and core it was saved on, and the store folder
/// that holds the pair (the ColdFire snapshot and the DSP state, plain files).
pub(super) struct ResumePoint {
    pub(super) token: String,
    pub(super) main: String,
    pub(super) core: String,
    pub(super) dir: PathBuf,
}

/// Why a checkpoint of the running pair was not made. The save goes on with the card overlay alone either way.
pub(super) enum Declined {
    /// The runtime is not a coupled pair the controller can save (stock, runtime off, no DSP session): nothing to report.
    Unsupported,
    /// A pair it could have saved, but did not (busy, an error): worth a log line.
    Failed(String),
    /// The wait ran out, with the job stopped (or told to stop): the card's files may hold what it wrote meanwhile, and the answer is lost.
    TimedOut,
}

/// How long a save may take in all: the waits (the read of the card, the checkpoint, stopping a checkpoint that ran late) end
/// `reserve` before `total`, which is left for writing the saved overlay and the document. `grace` is how long a late checkpoint's
/// stop may be waited for beyond the waits.
#[derive(Clone, Copy)]
pub(super) struct Patience {
    pub(super) total: Duration,
    pub(super) reserve: Duration,
    pub(super) grace: Duration,
}

/// A person waiting at Save or at a switch: a late checkpoint is stopped before the save goes on, so the card agrees with the document.
pub(super) const SAVE_PATIENCE: Patience = Patience {
    total: Duration::from_secs(30),
    reserve: Duration::from_secs(1),
    grace: Duration::from_secs(5),
};
/// The exit fallback, when the page did not decide the quit: 15 s from when it began. The waits (the question to the controller for the
/// card, the read of the card and the checkpoint) end after 10 s, a late checkpoint's stop is waited for 2 s more, and the rest is left
/// for compressing the running state and writing.
pub(super) const QUIT_PATIENCE: Patience = Patience {
    total: Duration::from_secs(15),
    reserve: Duration::from_secs(5),
    grace: Duration::from_secs(2),
};

impl Patience {
    /// What is left of it when `spent` is gone before the deadline starts.
    pub(super) fn after(self, spent: Duration) -> Self {
        Self {
            total: self.total.saturating_sub(spent),
            ..self
        }
    }
}

/// Where a deadline reads the time: the monotonic clock in the app, a scripted one in tests.
pub(super) trait Clock {
    fn now(&self) -> Instant;
}

/// The monotonic clock of the host.
pub(super) struct Monotonic;

impl Clock for Monotonic {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// The end of a save's waits, from when it begins.
pub(super) struct Deadline<'a> {
    clock: &'a dyn Clock,
    end: Instant,
    grace: Duration,
}

impl<'a> Deadline<'a> {
    pub(super) fn start(patience: Patience, clock: &'a dyn Clock) -> Self {
        Self {
            clock,
            end: clock.now() + patience.total.saturating_sub(patience.reserve),
            grace: patience.grace,
        }
    }

    /// What is left of the waits.
    pub(super) fn remaining(&self) -> Duration {
        self.end.saturating_duration_since(self.clock.now())
    }

    /// How long stopping a late checkpoint may be waited for: what is left, and the grace after it.
    pub(super) fn to_stop(&self) -> Duration {
        self.remaining() + self.grace
    }
}
