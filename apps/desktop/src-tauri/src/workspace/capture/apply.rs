//! What a capture puts into the document that is persisted with it: the machine fields and nothing else (`document/machine.rs`): the
//! overlay the card names, the snapshot pair (which belongs to that overlay) and the image the card runs. The user's fields, the runtime
//! and DSP choices among them, are never touched: a card that runs other choices keeps its checkpoint but not its running state.
use super::Capture;
use crate::workspace::document::{Document, Machine, Taken};

impl Capture {
    /// The document as it is persisted with this capture.
    pub(in crate::workspace) fn apply(&self, document: &mut Document) -> Result<(), String> {
        let emulator = document.emulator_mut()?;
        let next = Machine::captured(
            &emulator.machine(),
            self.image.clone(),
            self.runs_choices,
            self.overlay.as_ref().map(|o| o.sha256.clone()),
            self.snapshot.as_ref().map(|s| Taken {
                token: s.token.clone(),
                main: s.main.clone(),
                core: s.core.clone(),
                saved_ms: s.taken_ms,
            }),
        );
        emulator.set_machine(next);
        Ok(())
    }
}
