//! Save As: the page's document (under a new id) written as a new folder. The blobs come from the capture, from the working folder of the
//! workspace it is a copy of, and from its folder.
use super::{
    bundle::WorkingCard,
    capture::{Mode, capture},
    document::Document,
    layout,
    persist::Staged,
    source::Source,
    store::legacy_pair,
    working::Places,
    written::Written,
};
use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SaveAs {
    destination: PathBuf,
    document: Value,
    #[serde(default)]
    capture: Mode,
    card: Option<PathBuf>,
    /// The folder of the workspace this is a copy of, when there is one.
    from: Option<PathBuf>,
    /// The controller's snapshot store (see `store`). Set by the command, never by the page.
    #[serde(skip)]
    store: Option<PathBuf>,
}

impl SaveAs {
    pub(super) fn with_store(mut self, store: PathBuf) -> Self {
        self.store = Some(store);
        self
    }

    #[cfg(test)]
    pub(super) fn new(
        destination: PathBuf,
        document: Value,
        mode: Mode,
        card: Option<PathBuf>,
        from: Option<PathBuf>,
    ) -> Self {
        Self {
            destination,
            document,
            capture: mode,
            card,
            from,
            store: None,
        }
    }
}

pub(super) fn save_as(
    working: &impl WorkingCard,
    workspaces: &Path,
    slot: &Path,
    input: SaveAs,
) -> Result<Written, String> {
    let mut document = Document::from_value(input.document)?;
    let captured = match (&input.card, document.emulator()) {
        (Some(card), Ok(emulator)) => {
            capture(working, card, input.capture, emulator.firmware(), None)?
        }
        _ => None,
    };
    if let Some(captured) = &captured {
        captured.apply(&mut document)?;
    }
    // the workspace it copies: its working folder is named by the id its folder's document has
    let previous = input
        .from
        .as_deref()
        .map(|root| Places::of(workspaces, slot, root))
        .transpose()?;
    let mut sources: Vec<Source> = captured.iter().map(Source::Capture).collect();
    if let Some(places) = &previous {
        sources.extend(places.search().into_iter().map(Source::Location));
    }
    let legacy = legacy_pair(input.store.as_deref(), &document, |blob| {
        captured.as_ref().is_some_and(|c| c.find(blob).is_some())
            || previous
                .as_ref()
                .is_some_and(|p| p.search().iter().any(|at| at.has(blob)))
    })?;
    if let Some((_, blob, files)) = &legacy {
        sources.push(Source::Files(blob.clone(), files.clone()));
    }
    let stage = Staged::begin(&input.destination)?;
    let root = stage.finish(&document, &sources)?;
    // the copy looks as the workspace it copies does
    // (the folder is committed: a layout that does not copy is logged and never fails the Save As)
    if let Some(from) = &input.from
        && let Err(error) = layout::copy(from, &root)
    {
        eprintln!(
            "workspace: the layout was not copied to {}: {error}",
            root.display()
        );
    }
    Ok(Written::new(root, &document))
}

#[cfg(test)]
mod tests;
