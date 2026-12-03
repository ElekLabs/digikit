//! The controller's snapshot store, read for one thing: a workspace written before snapshots lived in the workspace (`dk.workspace/2`)
//! names a running state (`resume.token`) that only the store holds. The entry whose marker names the token is the pair; a persist copies
//! it into the workspace (gzip), after which the workspace is self-contained.
use super::{
    blob::Blob,
    bundle::OpenWorkspace,
    document::{Document, problem},
    gzip,
    working::Places,
};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

/// The marker file of a checkpoint entry, and the two plain files of its pair (the controller's names).
const MARKER: &str = "checkpoint.json";
const SNAPSHOT: &str = "digi-audio-m5.snap";
const SNAPSHOT_DSP: &str = "digi-audio-m5.snap.dsp";

/// The store folder the controller uses: `DIGI_SNAPSHOT_DIR`, else `patched` in the run folder.
pub(super) fn root(run: &Path) -> PathBuf {
    std::env::var_os("DIGI_SNAPSHOT_DIR").map_or_else(|| run.join("patched"), PathBuf::from)
}

/// The entry of `token` in the store at `root`: its two plain files. The store is small, so the markers are scanned.
pub(super) fn find(root: &Path, token: &str) -> Option<(PathBuf, PathBuf)> {
    for entry in fs::read_dir(root).ok()?.flatten() {
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let dir = entry.path();
        let named = fs::read(dir.join(MARKER))
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .is_some_and(|m| m["token"] == token);
        let (snap, dsp) = (dir.join(SNAPSHOT), dir.join(SNAPSHOT_DSP));
        if named && snap.is_file() && dsp.is_file() {
            return Some((snap, dsp));
        }
    }
    None
}

/// What an open does with a saved running state a legacy workspace names (a document from before snapshots lived in the workspace). The
/// pair is wherever the workspace looks (its folder, its working folder), or in the controller's store (a persist copies it in), or
/// nowhere: then the document is returned without it, and `checkpoint_dropped` says so. Nothing is written.
pub(super) fn settle(opened: &mut OpenWorkspace, places: &Places, store: &Path) {
    let Ok(emulator) = opened.document.emulator_mut() else {
        return;
    };
    let Some(token) = emulator.resume().map(|r| r.token().to_string()) else {
        return;
    };
    let blob = Blob::Snapshot(token.clone());
    if places.search().iter().any(|at| at.has(&blob)) || find(store, &token).is_some() {
        return;
    }
    emulator.set_resume(None);
    opened.checkpoint_dropped = true;
}

/// The legacy running state `document` names, staged from the store at `store` when nothing else `has` it: the blob and its two gzip
/// files, in a temporary folder that lives as long as the result.
pub(super) fn legacy_pair(
    store: Option<&Path>,
    document: &Document,
    has: impl Fn(&Blob) -> bool,
) -> Result<Option<(TempDir, Blob, Vec<PathBuf>)>, String> {
    let (Some(store), Ok(emulator)) = (store, document.emulator()) else {
        return Ok(None);
    };
    let Some(resume) = emulator.resume() else {
        return Ok(None);
    };
    let blob = Blob::Snapshot(resume.token().into());
    if has(&blob) {
        return Ok(None);
    }
    Ok(stage(store, resume.token())?.map(|(dir, files)| (dir, blob, files)))
}

/// The pair of `token` as the two gzip files a snapshot blob is made of, in a temporary folder that lives as long as the result.
pub(super) fn stage(root: &Path, token: &str) -> Result<Option<(TempDir, Vec<PathBuf>)>, String> {
    let Some((snap, dsp)) = find(root, token) else {
        return Ok(None);
    };
    let dir = tempfile::Builder::new()
        .prefix(".tmp-store-")
        .tempdir()
        .map_err(problem)?;
    let (gz_snap, gz_dsp) = (dir.path().join("snap.gz"), dir.path().join("dsp.gz"));
    gzip::compress(&snap, &gz_snap)?;
    gzip::compress(&dsp, &gz_dsp)?;
    Ok(Some((dir, vec![gz_snap, gz_dsp])))
}

#[cfg(test)]
mod tests;
