//! The last step of `persist`: delete what the committed document does not name. Only the layout's own files are touched, never a file
//! a user keeps in the folder; and nothing written lately, so a blob a page is about to name (an attachment copied while this persist
//! ran) is not taken from under it.
use crate::workspace::{
    blob::{Blob, Writer, is_temporary},
    document::LEGACY_MANIFEST,
    dsp::hex_digest,
    layout::{LAYOUT, is_part},
    location::{LEGACY_BASE, Location},
};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

/// Whether a file of a folder of the layout is a blob.
type Ours = fn(&str) -> bool;

/// What was written this recently before the persist began is left for the next one.
const GRACE: Duration = Duration::from_secs(120);

pub(super) fn sweep(
    writer: &dyn Writer,
    location: &Location,
    named: &[Blob],
    started: SystemTime,
) -> Result<(), String> {
    let keep: HashSet<PathBuf> = named
        .iter()
        .flat_map(Blob::parts)
        .map(|part| location.root().join(part))
        .collect();
    let old = |path: &Path| {
        fs::symlink_metadata(path)
            .and_then(|m| m.modified())
            .is_ok_and(|at| at + GRACE < started)
    };
    let mut doomed = Vec::new();
    // each folder of the layout, and the files in it that are blobs (`ours`)
    let folders: [(&str, Ours); 5] = [
        ("", |_| false),
        ("card", |n| n.ends_with(".overlay")),
        ("card/base", |n| n.ends_with(".img")),
        ("snapshots", |n| n.ends_with(".gz")),
        ("attachments", |_| true),
    ];
    for (folder, ours) in folders {
        let Some(dir) = plain_folder(location.root(), folder) else {
            continue;
        };
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            // the window layout is the page's own file, written outside `persist`: never ours to take
            if folder.is_empty() && name == LAYOUT {
                continue;
            }
            let leftover = is_temporary(&name) || (folder.is_empty() && is_part(&name));
            if (leftover || (ours(&name) && !keep.contains(&path))) && old(&path) {
                doomed.push(path);
            }
        }
    }
    if let Some(dir) = plain_folder(location.root(), "dsp")
        && let Ok(entries) = fs::read_dir(dir)
    {
        for entry in entries.flatten() {
            let path = entry.path();
            let report = hex_digest(&entry.file_name().to_string_lossy());
            if report && !keep.contains(&path) && old(&path) {
                doomed.push(path);
            }
        }
    }
    // the base from before the hash names goes once the base is under its hash
    let legacy = location.root().join(LEGACY_BASE);
    let moved = named
        .iter()
        .filter(|b| b.is_base())
        .all(|b| location.holds(b));
    if moved && legacy.exists() {
        doomed.push(legacy);
    }
    // one manifest only: the legacy one is superseded
    let manifest = location.root().join(LEGACY_MANIFEST);
    if manifest.exists() && location.document_file().exists() {
        doomed.push(manifest);
    }
    for path in doomed {
        writer.remove(&path)?;
    }
    Ok(())
}

/// `root/folder` when no part of it below the root is a symbolic link: a link could lead the sweep out of the location. A link is logged and
/// the folder is left alone.
fn plain_folder(root: &Path, folder: &str) -> Option<PathBuf> {
    let mut at = root.to_path_buf();
    for part in folder.split('/').filter(|p| !p.is_empty()) {
        at.push(part);
        if fs::symlink_metadata(&at).is_ok_and(|m| m.file_type().is_symlink()) {
            eprintln!(
                "workspace: not sweeping {}: it is a symbolic link",
                at.display()
            );
            return None;
        }
    }
    Some(at)
}
