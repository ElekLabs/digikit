//! What a caller holds of a running baseline: it asks it to stop and hears how far it is.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use serde::Serialize;

/// The message of a run that was cancelled.
pub const CANCELLED: &str = "cancelled";

/// One stage of one device, with the renders done of those it needs.
#[derive(Clone, Debug, Serialize)]
pub struct RunProgress {
    pub module: String,
    pub device: String,
    pub stage: &'static str,
    pub done: usize,
    pub total: usize,
}

#[derive(Default)]
pub struct Control {
    cancelled: AtomicBool,
    listener: Option<Box<dyn Fn(RunProgress) + Send + Sync>>,
}

impl Control {
    /// A run that nobody listens to.
    pub const fn new() -> Self {
        Self {
            cancelled: AtomicBool::new(false),
            listener: None,
        }
    }

    pub fn listening(listener: impl Fn(RunProgress) + Send + Sync + 'static) -> Self {
        Self {
            cancelled: AtomicBool::new(false),
            listener: Some(Box::new(listener)),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    /// An error once the run is cancelled: every render asks before it starts.
    pub(crate) fn check(&self) -> Result<(), String> {
        if self.is_cancelled() {
            Err(CANCELLED.into())
        } else {
            Ok(())
        }
    }

    pub(crate) fn stage<'a>(
        &'a self,
        module: &str,
        device: &str,
        stage: &'static str,
        total: usize,
    ) -> Steps<'a> {
        let steps = Steps {
            control: self,
            progress: RunProgress {
                module: module.into(),
                device: device.into(),
                stage,
                done: 0,
                total,
            },
            done: AtomicUsize::new(0),
        };
        steps.tell(0);
        steps
    }
}

/// The count of one stage; its jobs run on several threads.
pub(crate) struct Steps<'a> {
    control: &'a Control,
    progress: RunProgress,
    done: AtomicUsize,
}

impl Steps<'_> {
    pub(crate) fn check(&self) -> Result<(), String> {
        self.control.check()
    }

    pub(crate) fn finished_one(&self) {
        self.tell(self.done.fetch_add(1, Ordering::Relaxed) + 1);
    }

    fn tell(&self, done: usize) {
        if let Some(listener) = &self.control.listener {
            listener(RunProgress {
                done,
                ..self.progress.clone()
            });
        }
    }
}
