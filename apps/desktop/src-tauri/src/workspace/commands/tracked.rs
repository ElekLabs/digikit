use super::super::{
    bundle::WorkingCard,
    document::{Document, problem},
    quit::Quit,
    resume::{Clock, Deadline, Monotonic, QUIT_PATIENCE},
    save::quit_save,
};
use super::places::paths;
use crate::state_dirs::StateDirs;
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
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

    /// The exit fallback, run as the app exits: keep the workspace unless the page kept it.
    pub(crate) fn checkpoint(&self, host: &crate::Host, dirs: &StateDirs, quit: &Quit) {
        let kept = paths(dirs).and_then(|(workspaces, slot)| {
            self.keep(&host.handle, &workspaces, &slot, quit, &Monotonic)
        });
        if let Err(error) = kept {
            log::error!(target: "workspace", "could not keep the workspace at quit: {error}");
        }
    }

    /// The tracked document, the working card's overlay and its running state go to the working folder, or the slot, within the quit's
    /// deadline. A saved workspace whose document and card are as saved has nothing to keep. After the page's approval nothing is written:
    /// it saved (and `Tracked`'s document may be older than that), or the user discarded.
    fn keep(
        &self,
        working: &impl WorkingCard,
        workspaces: &Path,
        slot: &Path,
        quit: &Quit,
        clock: &dyn Clock,
    ) -> Result<(), String> {
        if quit.page_decided() {
            return Ok(());
        }
        let Some((document, root)) = self.0.lock().map_err(problem)?.clone() else {
            return Ok(());
        };
        // one budget for the whole fallback: what the card's path takes comes off the capture's
        let began = clock.now();
        let card = working.path_by(&Deadline::start(QUIT_PATIENCE, clock)).ok();
        quit_save(
            working,
            workspaces,
            slot,
            root,
            document,
            card,
            QUIT_PATIENCE.after(clock.now().saturating_duration_since(began)),
            clock,
        )
        .map(drop)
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
