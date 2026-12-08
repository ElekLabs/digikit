//! Export Card Image: the workspace's card as one `.img` file, the base image with the overlay written over it. The files are the ones
//! the document names (the working folder first, then the saved folder), so a running card is exported after a capture of its overlay.
use super::{
    blob::Blob,
    document::{Document, problem},
    mount::find,
    sparse,
    working::Places,
};
use std::{
    fs::{self, OpenOptions},
    io::{Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

const SECTOR: usize = 512;

/// The base image of the document's card and its overlay, where the places hold them.
pub(super) fn card_files(
    places: &Places,
    document: &Document,
) -> Result<(PathBuf, Option<PathBuf>), String> {
    let emulator = document.emulator()?;
    let base_sha = emulator
        .base_sha256()
        .ok_or("the workspace has no base card hash")?;
    let base = find(places, &Blob::Base(base_sha.into()))
        .ok_or("Card image not found.")?
        .remove(0);
    let overlay = emulator
        .checkpoint()
        .map(|sha| {
            find(places, &Blob::Overlay(sha.into()))
                .map(|mut found| found.remove(0))
                .ok_or("Card checkpoint not found.")
        })
        .transpose()?;
    Ok((base, overlay))
}

/// Write base plus overlay to `destination` through a `.part` file beside it, then rename it into place. The base is copied sparsely (the
/// card is up to 4 GB and mostly empty).
pub(super) fn export_card(
    base: &Path,
    overlay: Option<&Path>,
    destination: &Path,
) -> Result<(), String> {
    let mut name = destination
        .file_name()
        .ok_or("choose a file name")?
        .to_os_string();
    name.push(".part");
    let part = destination.with_file_name(name);
    let _ = fs::remove_file(&part);
    let written = write_card(base, overlay, &part).and_then(|()| {
        // a replaced file goes only when the new one is whole
        fs::rename(&part, destination).map_err(problem)
    });
    if written.is_err() {
        let _ = fs::remove_file(&part);
    }
    written
}

fn write_card(base: &Path, overlay: Option<&Path>, part: &Path) -> Result<(), String> {
    sparse::copy(base, part).map_err(problem)?;
    let mut file = OpenOptions::new().write(true).open(part).map_err(problem)?;
    if let Some(overlay) = overlay {
        let sectors = plusdrive_format::parse_overlay(&fs::read(overlay).map_err(problem)?)
            .map_err(problem)?;
        let mut end = file.metadata().map_err(problem)?.len();
        for s in &sectors {
            let start = s.sector * SECTOR as u64;
            end = end.max(start + SECTOR as u64);
            // write each run of bytes the guest wrote, not the whole sector
            let mut i = 0;
            while i < SECTOR {
                if s.written[i / 8] & (1 << (i % 8)) == 0 {
                    i += 1;
                    continue;
                }
                let first = i;
                while i < SECTOR && s.written[i / 8] & (1 << (i % 8)) != 0 {
                    i += 1;
                }
                file.seek(SeekFrom::Start(start + first as u64))
                    .map_err(problem)?;
                file.write_all(&s.data[first..i]).map_err(problem)?;
            }
        }
        file.set_len(end).map_err(problem)?;
    }
    file.sync_all().map_err(problem)
}

#[cfg(test)]
mod tests;
