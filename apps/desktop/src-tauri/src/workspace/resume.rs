//! What a workspace keeps of a checkpoint of the running pair, and when it is still good.
use super::document::{Document, Resume};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// What the controller's `checkpoint` answers for the pair it saved.
pub(super) struct ResumePoint {
    pub(super) token: String,
    pub(super) main: String,
    pub(super) core: String,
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
/// The app on its way out: everything is done by the deadline, and a late checkpoint is told to stop without waiting for it.
pub(super) const QUIT_PATIENCE: Patience = Patience {
    total: Duration::from_secs(5),
    reserve: Duration::from_secs(1),
    grace: Duration::ZERO,
};

/// The end of a save's waits, from when it begins.
pub(super) struct Deadline {
    end: Instant,
    grace: Duration,
}

impl Deadline {
    pub(super) fn start(patience: Patience) -> Self {
        Self {
            end: Instant::now() + patience.total.saturating_sub(patience.reserve),
            grace: patience.grace,
        }
    }

    /// What is left of the waits.
    pub(super) fn remaining(&self) -> Duration {
        self.end.saturating_duration_since(Instant::now())
    }

    /// How long stopping a late checkpoint may be waited for: what is left, and the grace after it.
    pub(super) fn to_stop(&self) -> Duration {
        self.remaining() + self.grace
    }
}

impl Document {
    /// The checkpoint of the running pair belongs to this document's card overlay now.
    pub(super) fn keep_resume(&mut self, point: ResumePoint) {
        self.resume = Some(Resume {
            overlay: self.checkpoint.clone(),
            token: point.token,
            main: point.main,
            core: point.core,
            saved_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64),
        });
    }

    /// The saved running state, while the card is still the overlay it was saved with. A later overlay-only save moves the card on.
    pub(super) fn live_resume(&self) -> Option<&Resume> {
        self.resume
            .as_ref()
            .filter(|resume| resume.overlay == self.checkpoint)
    }
}
