//! The blobs a document names: what `persist` must find, and what the sweep keeps.
use super::Document;
use crate::workspace::blob::Blob;

/// A token or digest is one plain file name part.
fn plain(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 128
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

impl Document {
    /// The blobs this document names, each once: the card base, the overlay, the snapshot pair and the DSP report. The
    /// emulator section needs its base (`open` gives an older document its hash); a hardware-only workspace names none of the card's.
    pub(in crate::workspace) fn blobs(&self) -> Result<Vec<Blob>, String> {
        let mut blobs = Vec::new();
        if let Some(emulator) = &self.emulator {
            blobs.push(Blob::Base(
                emulator
                    .base_sha256()
                    .ok_or("the workspace has no base card hash")?
                    .into(),
            ));
            if let Some(sha) = emulator.checkpoint() {
                blobs.push(Blob::Overlay(sha.into()));
            }
            if let Some(resume) = emulator.resume() {
                if !plain(resume.token()) {
                    return Err("invalid snapshot token".into());
                }
                blobs.push(Blob::Snapshot(resume.token().into()));
            }
        }
        if let Some(folder) = self.dsp.as_ref().and_then(|d| d.report_folder.as_deref()) {
            let digest = folder.strip_prefix("dsp/").filter(|d| plain(d));
            blobs.push(Blob::Report(
                digest.ok_or("invalid DSP report folder")?.into(),
            ));
        }
        Ok(blobs)
    }
}
