//! Attach a capture, WAV or audio report: the file goes into the workspace's working folder (the slot for an unsaved one) as a blob, and
//! its list entry comes back. The document is the page's: the entry goes into it as an edit and the file reaches the saved folder with
//! the next Save.
use super::{
    blob::atomic,
    document::{Attachment, TargetKind, problem},
    location::Location,
};
use digi_control::firmware::sha256_hex;
use serde_json::Value;
use std::{fs, path::PathBuf};

pub(super) fn attach(
    into: &Location,
    source: PathBuf,
    target: Option<TargetKind>,
) -> Result<Attachment, String> {
    let name = source
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("invalid file name")?
        .to_string();
    let bytes = fs::read(&source).map_err(problem)?;
    let (kind, ext) = if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE") {
        ("audio", "wav")
    } else {
        let value: Value = serde_json::from_slice(&bytes).map_err(problem)?;
        match value["schema"].as_str() {
            Some("dk.profile/1" | "dk.calcaptures/1") => ("capture", "capture.json"),
            Some("dk.audio-render/1" | "dk.audio-compare/1") => ("comparison", "json"),
            _ => return Err("not a supported capture, WAV or audio report".into()),
        }
    };
    let leaf = format!("{}.{ext}", sha256_hex(&bytes));
    let dir = into.root().join("attachments");
    fs::create_dir_all(&dir).map_err(problem)?;
    if dir.canonicalize().map_err(problem)?
        != into
            .root()
            .canonicalize()
            .map_err(problem)?
            .join("attachments")
    {
        return Err("workspace attachments folder must not be a symlink".into());
    }
    atomic(&dir, &leaf, &bytes)?;
    Ok(Attachment::new(
        name,
        kind.into(),
        format!("attachments/{leaf}"),
        target,
    ))
}
