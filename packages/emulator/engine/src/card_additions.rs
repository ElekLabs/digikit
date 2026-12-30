//! Entries a card is built with beyond the files of its folder: store files and the module selection. The folder is read as it is (never
//! copied or linked): the builder adds these to what it scanned, a file at the same store path replacing the folder's.
use plusdrive_format::{CardLayout, StoreFile, Tree};

/// Store files (paths relative to `digikit/`) and a selection (store paths, load order) to put on the card over the folder's own.
#[derive(Clone, Debug, Default)]
pub struct CardAdditions {
    pub store: Vec<StoreFile>,
    /// `Some` replaces the folder's `digikit/selection.txt`.
    pub selection: Option<Vec<String>>,
}

impl CardAdditions {
    pub fn is_empty(&self) -> bool {
        self.store.is_empty() && self.selection.is_none()
    }

    /// Put the entries into the scanned `tree`. A card with no module store takes none of them.
    pub(crate) fn apply(&self, tree: &mut Tree, layout: &CardLayout) -> Result<(), String> {
        if self.is_empty() {
            return Ok(());
        }
        if layout.store.is_none() {
            return Err("this device's card has no module store".into());
        }
        for file in &self.store {
            tree.store.retain(|held| held.path != file.path);
            tree.store.push(file.clone());
        }
        if let Some(paths) = &self.selection {
            tree.selection = Some(paths.clone());
        }
        Ok(())
    }
}
