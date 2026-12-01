//! What a workspace keeps of a checkpoint of the running pair, and when it is still good.
use super::document::{Document, Resume};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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
    /// A pair it could have saved, but did not (not at a quiet point in time, busy, an error): worth a log line.
    Failed(String),
}

/// How long a save waits for a checkpoint: a person waiting at Save or at a switch, the app on its way out.
pub(super) const SAVE_BOUND: Duration = Duration::from_secs(30);
pub(super) const QUIT_BOUND: Duration = Duration::from_secs(5);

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
