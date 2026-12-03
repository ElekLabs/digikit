//! `persist(location, document, sources)`: the one write of a workspace. The document passed in is the complete truth; nothing of the old
//! document is read or merged.
//!
//! 1. Check the document as a document read from a folder is checked.
//! 2. Blobs: each blob the document names that the location does not have is copied from the first source that has it (temp, fsync,
//!    rename). A blob none has refuses the persist before anything is written.
//! 3. Commit: replace `workspace.json` atomically.
//! 4. Sweep: delete the blobs the document does not name, and leftover temporary files.
//!
//! A crash at any point leaves the old version or the new one, both complete: blobs are named by content, so the old document still finds
//! its own, and the new document is not there until the commit.
use super::{
    blob::{Blob, Writer},
    document::{Document, MANIFEST, problem},
    location::Location,
    source::Source,
};
use digi_control::firmware::sha256_hex;
use std::{fs, time::SystemTime};

mod staged;
mod sweep;

pub(super) use staged::Staged;

/// Persist `document` into `location`. `sources` are tried in order for a blob the location lacks. `backing` are locations that count as
/// holding a blob without it being copied (a working folder does not copy the saved folder's card base: a mount finds it there).
pub(super) fn persist(
    writer: &dyn Writer,
    location: &Location,
    document: &Document,
    sources: &[Source],
    backing: &[&Location],
) -> Result<(), String> {
    let started = SystemTime::now();
    // 1. check
    let checked = Document::from_value(serde_json::to_value(document).map_err(problem)?)?;
    let bytes = checked.bytes()?;
    let named = checked.blobs()?;
    // 2. blobs
    let location_first = Source::Location(location);
    let all: Vec<&Source> = std::iter::once(&location_first).chain(sources).collect();
    let mut puts = Vec::new();
    for blob in &named {
        if location.holds(blob) || backing.iter().any(|b| b.has(blob)) {
            continue;
        }
        let from = all.iter().find_map(|s| s.find(blob)).ok_or_else(|| {
            format!(
                "the workspace needs a file that is not here: {}",
                describe(blob)
            )
        })?;
        puts.push((blob, from));
    }
    for (blob, from) in puts {
        if let Blob::Overlay(sha) = blob
            && let Ok(bytes) = fs::read(&from[0])
            && &sha256_hex(&bytes) != sha
        {
            return Err("a card checkpoint failed its checksum".into());
        }
        for (part, from) in blob.parts().iter().zip(from) {
            writer.put(blob, &from, &location.root().join(part))?;
        }
    }
    // 3. commit
    // the same bytes are already the document: persisting again changes nothing (not even the file's time)
    if fs::read(location.document_file()).ok().as_deref() != Some(bytes.as_slice()) {
        writer.commit(location.root(), MANIFEST, &bytes)?;
    }
    // 4. sweep
    sweep::sweep(writer, location, &named, started)
}

fn describe(blob: &Blob) -> String {
    let parts: Vec<_> = blob
        .parts()
        .iter()
        .map(|p| p.display().to_string())
        .collect();
    parts.join(", ")
}

#[cfg(test)]
mod tests;
