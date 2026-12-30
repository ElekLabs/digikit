//! Save, autosave, recovery copy and the quit: one `persist` of the page's document, with a capture of the working card as the mode says.
use super::{
    blob::Disk,
    bundle::WorkingCard,
    capture::{Mode, capture},
    document::{Document, problem},
    persist::persist,
    resume::{Clock, Patience, SAVE_PATIENCE},
    source::Source,
    working::Places,
    written::Written,
};
use digi_control::cards::RESUME_KEY;
use serde::Deserialize;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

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
            unless_saved: false,
        }
    }

    /// The tracked document at quit, to the working folder, with what `card` names of the working card.
    fn quit(
        root: PathBuf,
        document: Document,
        card: Option<(PathBuf, Mode)>,
    ) -> Result<Self, String> {
        let (card, capture) = card.map_or((None, Mode::None), |(card, mode)| (Some(card), mode));
        Ok(Self {
            root,
            target: Target::Working,
            document: serde_json::to_value(document).map_err(problem)?,
            capture,
            card,
            unless_saved: true,
        })
    }
}

/// What the quit keeps when the page cannot: the tracked document, the working card's overlay and the running state, to the working folder
/// (or the slot). A running state that is not saved in time leaves the card alone (`capture`). A write that fails with the running state
/// (no room for the pair) is tried with the overlay alone, then with the document alone (another firmware, a card that does not answer in
/// time), all within `patience`. After a failed write the live card names no checkpoint: the one it named may be in no document.
#[allow(clippy::too_many_arguments)]
pub(super) fn quit_save(
    working: &impl WorkingCard,
    workspaces: &Path,
    slot: &Path,
    root: PathBuf,
    document: Document,
    card: Option<PathBuf>,
    patience: Patience,
    clock: &dyn Clock,
) -> Result<Written, String> {
    let began = clock.now();
    let write = |card| {
        let input = Save::quit(root.clone(), document.clone(), card)?;
        let left = patience.after(clock.now().saturating_duration_since(began));
        save(working, workspaces, slot, input, Some(left))
    };
    if let Some(card) = card {
        for (mode, instead) in [
            (Mode::Snapshot, "the card alone"),
            (Mode::Overlay, "the document alone"),
        ] {
            match write(Some((card.clone(), mode))) {
                Ok(written) => return Ok(written),
                Err(why) => {
                    log::warn!(target: "workspace",
                        "the card could not be captured at quit ({why}): keeping {instead}"
                    );
                    let _ = fs::remove_file(card.with_file_name(RESUME_KEY));
                }
            }
        }
    }
    write(None)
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
            .is_ok_and(|saved| !super::document::newer(&saved, &document))
    {
        return Ok(Written::new(places.saved.root().to_path_buf(), &document));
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
