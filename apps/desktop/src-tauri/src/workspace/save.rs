//! Save, autosave, recovery copy and the quit: one `persist` of the page's document, with a capture of the working card as the mode says.
use super::{
    blob::Disk,
    bundle::WorkingCard,
    capture::{Mode, capture},
    document::{Document, problem},
    persist::persist,
    resume::{Patience, SAVE_PATIENCE},
    source::Source,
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
}

impl Save {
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
        })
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
    let mut sources: Vec<Source> = captured.iter().map(Source::Capture).collect();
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
