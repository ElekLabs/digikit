//! Where the engine's events leave the controller: named, stamped with the session and sent to the subscribers.

use super::*;

/// The event sink of the engine, and the session id the webview protocol checks (it travels with every event).
pub(super) struct EventOut {
    events: Events,
    session: AtomicU64,
}

impl EventOut {
    pub(super) fn new(events: Events) -> Self {
        Self {
            events,
            session: AtomicU64::new(0),
        }
    }

    pub(super) fn session(&self) -> u64 {
        self.session.load(Ordering::Relaxed)
    }

    pub(super) fn set_session(&self, session: u64) {
        self.session.store(session, Ordering::Relaxed);
    }
}

impl engine::EngineEvents for EventOut {
    fn emit(&self, at: engine::Stamp, event: EngineEvent) {
        if matches!(event, EngineEvent::SessionStarted { .. }) {
            self.set_session(self.session().max(1));
        }
        let (kind, data) = event.wire();
        let mut event = json!({
            "kind": kind, "session": self.session(), "epoch": at.epoch,
            "icount": at.icount, "elapsed": at.elapsed,
        });
        if let Value::Object(map) = data {
            for (key, value) in map {
                event[key] = value;
            }
        }
        self.events.emit(event);
    }
}
