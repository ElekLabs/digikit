//! What a capture puts into the document that is persisted with it: the firmware pin, the overlay the card names, and the snapshot pair
//! (which belongs to that overlay).
use super::Capture;
use crate::workspace::document::Document;

impl Capture {
    /// The document as it is persisted with this capture. Only the emulator section changes.
    pub(in crate::workspace) fn apply(&self, document: &mut Document) -> Result<(), String> {
        let emulator = document.emulator_mut()?;
        let fw = emulator.firmware_mut();
        let runtime = self.image != fw.sha256();
        fw.pin(self.image.clone(), runtime, self.dsp_enabled);
        emulator.set_checkpoint(self.overlay.as_ref().map(|o| o.sha256.clone()));
        if let Some(s) = &self.snapshot {
            emulator.keep_resume(s.token.clone(), s.main.clone(), s.core.clone(), s.taken_ms);
        }
        Ok(())
    }
}
