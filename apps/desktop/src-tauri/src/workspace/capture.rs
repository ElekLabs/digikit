//! `capture`: what the working card is at this moment, as temporary files. It reads the card's overlay, hashes it, and (when asked, and
//! the emulator runs a pair the controller can save) has the controller checkpoint the running state and reads the pair back from the
//! store folder. It writes no location and changes no document; `persist` takes the files from here (`Source::Capture`).
use super::{
    blob::Blob,
    bundle::{CardCheckpoint, WorkingCard},
    document::{Firmware, problem},
    gzip,
    resume::{Clock, Deadline, Declined, Monotonic, Patience, SAVE_PATIENCE},
};
use digi_control::{cards::RESUME_KEY, controller::overlay_path, firmware::sha256_hex};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

mod apply;
#[cfg(test)]
mod tests;

/// The snapshot files the controller keeps in a store folder.
const SNAPSHOT: &str = "digi-audio-m5.snap";
const SNAPSHOT_DSP: &str = "digi-audio-m5.snap.dsp";

/// What a persist takes from the card.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Mode {
    /// The card is not read (the document alone, or a hardware workspace).
    #[default]
    None,
    /// The overlay.
    Overlay,
    /// The overlay and the running state: a pause of one to three seconds. A runtime that cannot be saved gives the overlay alone.
    Snapshot,
}

pub(super) struct Overlay {
    sha256: String,
    file: NamedTempFile,
}

/// The snapshot pair the controller saved, in gzip.
pub(super) struct Snapshot {
    token: String,
    main: String,
    core: String,
    snap: NamedTempFile,
    dsp: NamedTempFile,
    /// When the checkpoint was read (ms since the epoch).
    taken_ms: u64,
}

pub(super) struct Capture {
    /// The image the card runs: the document's image pin becomes this.
    image: String,
    /// The card runs the runtime and DSP choices the document has: only then is its running state the document's (`Machine::captured`).
    runs_choices: bool,
    /// None: the card has no writes (the checkpoint is "none", not that of an empty file).
    overlay: Option<Overlay>,
    snapshot: Option<Snapshot>,
}

impl Capture {
    /// The places of `blob` in this capture.
    pub(super) fn find(&self, blob: &Blob) -> Option<Vec<PathBuf>> {
        match blob {
            Blob::Overlay(sha) => self
                .overlay
                .as_ref()
                .filter(|o| &o.sha256 == sha)
                .map(|o| vec![o.file.path().to_path_buf()]),
            Blob::Snapshot(token) => self
                .snapshot
                .as_ref()
                .filter(|s| &s.token == token)
                .map(|s| vec![s.snap.path().to_path_buf(), s.dsp.path().to_path_buf()]),
            _ => None,
        }
    }
}

fn overlay_of(bytes: &[u8]) -> Result<Overlay, String> {
    let file = NamedTempFile::new().map_err(problem)?;
    fs::write(file.path(), bytes).map_err(problem)?;
    Ok(Overlay {
        sha256: sha256_hex(bytes),
        file,
    })
}

/// Read the working card `card` as `mode` says. `pin` is the document's firmware: a card that runs another one is refused before the
/// running state is asked for. `patience` bounds the whole capture (the quit has one; a Save that waits for the pair has its own).
pub(super) fn capture(
    working: &impl WorkingCard,
    card: &Path,
    mode: Mode,
    pin: &Firmware,
    patience: Option<Patience>,
) -> Result<Option<Capture>, String> {
    capture_on(&Monotonic, working, card, mode, pin, patience)
}

/// `capture` with the deadline read from `clock`.
pub(super) fn capture_on(
    clock: &dyn Clock,
    working: &impl WorkingCard,
    card: &Path,
    mode: Mode,
    pin: &Firmware,
    patience: Option<Patience>,
) -> Result<Option<Capture>, String> {
    if mode == Mode::None {
        return Ok(None);
    }
    let patience = patience.or((mode == Mode::Snapshot).then_some(SAVE_PATIENCE));
    let deadline = patience.map(|p| Deadline::start(p, clock));
    let read = match &deadline {
        Some(deadline) => working.read_by(card, deadline)?,
        None => working.read(card)?,
    };
    read.check(pin)?;
    let runs_choices = read.runs_choices_of(pin);
    let (image, bytes) = read.into_parts();
    let mut captured = Capture {
        image,
        runs_choices,
        overlay: None,
        snapshot: None,
    };
    // A running state of other choices than the document's would not be restored by it: none is asked for
    let point = match (&deadline, mode) {
        (Some(deadline), Mode::Snapshot) if runs_choices => ask(working, card, deadline),
        _ => None,
    };
    let Some(point) = point else {
        captured.overlay = Some(overlay_of(&bytes)?);
        return Ok(Some(captured));
    };
    // The card as the checkpoint left it: the overlay file it wrote is the one the key hashes, so it is the one kept. With no file the
    // card has no writes at all.
    captured.overlay = match fs::read(overlay_path(card)) {
        Ok(saved) => Some(overlay_of(&saved)?),
        Err(_) => None,
    };
    match pair(&point.dir) {
        Ok((snap, dsp)) => {
            captured.snapshot = Some(Snapshot {
                token: point.token,
                main: point.main,
                core: point.core,
                snap,
                dsp,
                taken_ms: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis() as u64),
            })
        }
        Err(why) => log::warn!(target: "workspace",
            "the checkpoint's files could not be read, saving the card alone: {why}"
        ),
    }
    Ok(Some(captured))
}

/// The checkpoint of the running pair, or why there is none (said in the log when it is worth it).
fn ask(
    working: &impl WorkingCard,
    card: &Path,
    deadline: &Deadline<'_>,
) -> Option<super::resume::ResumePoint> {
    match working.checkpoint(card, deadline) {
        Ok(point) => Some(point),
        Err(Declined::Unsupported) => None,
        Err(Declined::Failed(why)) => {
            log::warn!(target: "workspace",
                "no checkpoint of the running state, saving the card alone: {why}"
            );
            None
        }
        Err(Declined::TimedOut) => {
            log::warn!(target: "workspace",
                "the checkpoint of the running state ran late, saving the card alone"
            );
            // The late job may have written the card's token and overlay: the live card no longer names a checkpoint, as the
            // document does not
            let _ = fs::remove_file(card.with_file_name(RESUME_KEY));
            None
        }
    }
}

/// The two files of the pair in a store folder, gzip, as temporary files.
fn pair(dir: &Path) -> Result<(NamedTempFile, NamedTempFile), String> {
    let zip = |name: &str| {
        let out = NamedTempFile::new().map_err(problem)?;
        gzip::compress(&dir.join(name), out.path())?;
        Ok::<_, String>(out)
    };
    Ok((zip(SNAPSHOT)?, zip(SNAPSHOT_DSP)?))
}

impl CardCheckpoint {
    /// The card runs the document's firmware, as a base or as the patched image the pin names: a card of another image or base belongs to
    /// another workspace, so its capture is refused.
    pub(super) fn check(&self, fw: &Firmware) -> Result<(), String> {
        if fw.sha256() != self.image() && fw.sha256() != self.base() {
            return Err("the running firmware does not match the workspace firmware".into());
        }
        if fw
            .image_sha256()
            .is_some_and(|expected| expected != self.image())
        {
            return Err("the running patch image has changed".into());
        }
        Ok(())
    }

    /// The card runs the runtime and DSP choices the document has. A card that runs others is still this workspace's (the user may have
    /// changed the choice since it started): its checkpoint is kept, its running state is not (`Machine::captured`).
    pub(super) fn runs_choices_of(&self, fw: &Firmware) -> bool {
        (self.image() != fw.sha256()) == fw.runtime() && self.dsp() == fw.dsp()
    }
}
