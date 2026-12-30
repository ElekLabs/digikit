//! The one job of a host that runs the baseline for a user: a declare or a run. A cancel is kept by the id of the job, so it
//! also stops a call of that job which has not started.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::control::Control;

#[cfg(test)]
mod tests;

#[derive(Default)]
struct Held {
    cancelled: Option<String>,
    running: Option<(String, Arc<Control>)>,
}

#[derive(Default)]
pub struct Jobs(Mutex<Held>);

impl Jobs {
    fn lock(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A call of the job `id` starts. An error while another call runs.
    pub fn enter(&self, id: &str, control: Arc<Control>) -> Result<(), String> {
        let mut held = self.lock();
        if held.running.is_some() {
            return Err("A baseline run is in progress.".into());
        }
        if held.cancelled.as_deref() == Some(id) {
            control.cancel();
        }
        held.running = Some((id.into(), control));
        Ok(())
    }

    /// The running call ended.
    pub fn leave(&self) {
        self.lock().running = None;
    }

    /// Stops the job `id`: its running call and every later one.
    pub fn cancel(&self, id: &str) {
        let mut held = self.lock();
        held.cancelled = Some(id.into());
        if let Some((running, control)) = &held.running
            && running == id
        {
            control.cancel();
        }
    }
}
