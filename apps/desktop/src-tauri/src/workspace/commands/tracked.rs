use super::super::{
    bundle::WorkingCard,
    document::{Document, problem},
    resume::{Deadline, Monotonic, QUIT_PATIENCE},
    save::quit_save,
};
use super::places::paths;
use crate::state_dirs::StateDirs;
use serde_json::Value;
use std::{path::PathBuf, sync::Mutex, time::Instant};
use tauri::State;

/// The page's latest document and where it is (the folder or the slot), kept in memory for the quit: when the page cannot answer, the app
/// writes this to the working folder. The page sends every new document.
#[derive(Default)]
pub(crate) struct Tracked(Mutex<Option<(Document, PathBuf)>>);

impl Tracked {
    /// Hold `document` (at `root`), or nothing.
    fn hold(&self, held: Option<(Document, PathBuf)>) -> Result<(), String> {
        *self.0.lock().map_err(problem)? = held;
        Ok(())
    }

    /// Forget the document when it is the workspace `id`: its working folder was just discarded, and a quit must not recreate it.
    pub(super) fn forget(&self, id: &str) -> Result<(), String> {
        let mut held = self.0.lock().map_err(problem)?;
        if held
            .as_ref()
            .is_some_and(|(document, _)| document.id() == id)
        {
            *held = None;
        }
        Ok(())
    }

    /// The quit with no answer from the page: the tracked document and the working card's overlay (no running state: nothing waits for a
    /// pause) go to the working folder, or the slot, within the quit's deadline. A saved workspace whose document is as saved has nothing
    /// to keep.
    pub(crate) fn checkpoint(&self, host: &crate::Host, dirs: &StateDirs) {
        let Some((document, root)) = self.0.lock().ok().and_then(|t| t.clone()) else {
            return;
        };
        let run = || -> Result<(), String> {
            let (workspaces, slot) = paths(dirs)?;
            // one budget for the whole fallback: what the card's path takes comes off the capture's
            let began = Instant::now();
            let card = host
                .handle
                .path_by(&Deadline::start(QUIT_PATIENCE, &Monotonic))
                .ok();
            quit_save(
                &host.handle,
                &workspaces,
                &slot,
                root,
                document,
                card,
                QUIT_PATIENCE.after(began.elapsed()),
            )
            .map(drop)
        };
        if let Err(error) = run() {
            log::error!(target: "workspace", "could not keep the workspace at quit: {error}");
        }
    }
}

/// Keep the page's latest document and its location in memory for the quit (none: nothing is open). Nothing is written.
#[tauri::command]
pub(crate) async fn workspace_track(
    tracked: State<'_, Tracked>,
    document: Option<Value>,
    root: Option<PathBuf>,
) -> Result<(), String> {
    let held = match (document, root) {
        (Some(document), Some(root)) => Some((Document::from_value(document)?, root)),
        _ => None,
    };
    tracked.hold(held)
}

#[cfg(test)]
mod tests;
