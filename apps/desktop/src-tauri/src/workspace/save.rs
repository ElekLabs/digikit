//! Save, autosave, recovery copy and the quit: one `persist` of the page's document, with a capture of the working card as the mode says.
use super::{
    blob::Disk,
    bundle::WorkingCard,
    capture::{Mode, capture},
    document::{Document, problem},
    persist::persist,
    resume::{Patience, SAVE_PATIENCE},
    source::Source,
    store::legacy_pair,
    working::Places,
    written::Written,
};
use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Where a persist writes: the workspace's folder (or the slot), or its working folder.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Target {
    Folder,
    Working,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Save {
    root: PathBuf,
    target: Target,
    document: Value,
    #[serde(default)]
    capture: Mode,
    /// The mounted working card, read when `capture` asks.
    card: Option<PathBuf>,
    /// Write nothing when the document, as the capture leaves it, is the one saved in the folder (a working copy of it would hold nothing
    /// new). The quit asks for this; the page's own saves never do.
    #[serde(skip)]
    unless_saved: bool,
    /// The controller's snapshot store: where a legacy running state is found (see `store`). Set by the command, never by the page.
    #[serde(skip)]
    store: Option<PathBuf>,
}

impl Save {
    pub(super) fn with_store(mut self, store: PathBuf) -> Self {
        self.store = Some(store);
        self
    }

    #[cfg(test)]
    pub(super) fn new(
        root: PathBuf,
        target: Target,
        document: Value,
        mode: Mode,
        card: Option<PathBuf>,
    ) -> Self {
        Self {
            root,
            target,
            document,
            capture: mode,
            card,
            unless_saved: false,
            store: None,
        }
    }

    /// The tracked document at quit: the overlay only, to the working folder.
    pub(super) fn quit(
        root: PathBuf,
        document: Document,
        card: Option<PathBuf>,
    ) -> Result<Self, String> {
        Ok(Self {
            root,
            target: Target::Working,
            document: serde_json::to_value(document).map_err(problem)?,
            capture: if card.is_some() {
                Mode::Overlay
            } else {
                Mode::None
            },
            card,
            unless_saved: true,
            store: None,
        })
    }
}

/// What the quit keeps when the page cannot answer: the tracked document and the working card's overlay, to the working folder (or the
/// slot). A capture that fails (another firmware, a card that does not answer in time) does not lose the document: it is kept then
/// without the card.
#[allow(clippy::too_many_arguments)]
pub(super) fn quit_save(
    working: &impl WorkingCard,
    workspaces: &Path,
    slot: &Path,
    root: PathBuf,
    document: Document,
    card: Option<PathBuf>,
    store: PathBuf,
    patience: Patience,
) -> Result<Written, String> {
    let with_card =
        Save::quit(root.clone(), document.clone(), card.clone())?.with_store(store.clone());
    match save(working, workspaces, slot, with_card, Some(patience)) {
        Err(why) if card.is_some() => {
            eprintln!(
                "workspace: the card could not be captured at quit ({why}): keeping the document alone"
            );
            save(
                working,
                workspaces,
                slot,
                Save::quit(root, document, None)?.with_store(store),
                None,
            )
        }
        done => done,
    }
}

/// `patience` bounds the capture when the caller has a deadline (the quit); a capture of the running state has its own.
pub(super) fn save(
    working: &impl WorkingCard,
    workspaces: &Path,
    slot: &Path,
    input: Save,
    patience: Option<Patience>,
) -> Result<Written, String> {
    let mut document = Document::from_value(input.document)?;
    let places = Places::for_document(workspaces, slot, &input.root, &document)?;
    if input.target == Target::Folder
        && let Ok(on_disk) = places.saved.read_document()
        && on_disk.id() != document.id()
    {
        return Err("this folder holds another workspace".into());
    }
    let patience = patience.or((input.capture == Mode::Snapshot).then_some(SAVE_PATIENCE));
    let captured = match (&input.card, document.emulator()) {
        (Some(card), Ok(emulator)) => {
            capture(working, card, input.capture, emulator.firmware(), patience)?
        }
        (Some(_), Err(none)) if input.capture != Mode::None => return Err(none.into()),
        _ => None,
    };
    if let Some(captured) = &captured {
        captured.apply(&mut document)?;
    }
    if input.unless_saved
        && places.working.root() != places.saved.root()
        && places
            .saved
            .read_document()
            .is_ok_and(|saved| super::working::same(&saved, &document))
    {
        return Ok(Written::new(places.saved.root().to_path_buf(), &document));
    }
    let mut sources: Vec<Source> = captured.iter().map(Source::Capture).collect();
    // a running state only the controller's store has (a workspace from before snapshots lived in the workspace) is copied in
    let legacy = legacy_pair(input.store.as_deref(), &document, |blob| {
        captured.as_ref().is_some_and(|c| c.find(blob).is_some())
            || places.search().iter().any(|at| at.has(blob))
    })?;
    if let Some((_, blob, files)) = &legacy {
        sources.push(Source::Files(blob.clone(), files.clone()));
    }
    let (location, backing) = match input.target {
        Target::Working if places.working.root() != places.saved.root() => {
            places.working.create()?;
            sources.push(Source::Location(&places.saved));
            (&places.working, vec![&places.saved])
        }
        _ => {
            if places.working.root() != places.saved.root() && places.working.exists() {
                sources.push(Source::Location(&places.working));
            }
            (&places.saved, Vec::new())
        }
    };
    persist(&Disk, location, &document, &sources, &backing)?;
    Ok(Written::new(location.root().to_path_buf(), &document))
}

#[cfg(test)]
mod tests;
