//! Publishing a checkpoint: the identity files the next load reads (the merged overlay, the session marker, the resume token) and the
//! pair staged and published under the key that load computes. The key hashes the card's identity as those files say it, so they are
//! written first.

use std::time::Instant;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::*;
use crate::{
    cards::{PRIVATE_CARD_MARKER, RESUME_KEY},
    overlay::{merge_overlay, overlay_path},
    pair_dir::{pair_staging_name, publish_pair},
    pair_key::{patched_pair_key, sharc_core_identity},
    resume::{MARKER, marker_bytes},
};

impl Engine {
    /// The pair at its quiet point: card overlay, identity files, publish. Names every file under the store's root and rebases the
    /// scenario clock, as `state.save` does.
    pub fn publish_checkpoint(&mut self, state: CheckpointState) -> EngineResult<Value> {
        let started = Instant::now();
        let CheckpointState {
            cf,
            dsp,
            overlay,
            image,
            pair,
            base_sha: loaded_base,
            icount,
            waited,
        } = state;
        let root = self.store.root();
        let sectors = overlay.len();
        let io =
            |what: &Path, e: std::io::Error| EngineError::io(format!("{}: {e}", what.display()));

        // stage the pair, DSP first (a snapshot without its sidecar is unusable; the snapshot marks the pair complete)
        let stem_name = image
            .parent()
            .and_then(Path::file_name)
            .map_or_else(|| "card".to_string(), |n| n.to_string_lossy().into_owned());
        let tmp = root.join(pair_staging_name(&stem_name));
        std::fs::create_dir_all(&tmp).map_err(|e| io(&tmp, e))?;
        let staged = (|| {
            for (name, bytes) in [
                ("digi-audio-m5.snap.dsp", &dsp),
                ("digi-audio-m5.snap", &cf),
            ] {
                std::fs::write(tmp.join(name), bytes).map_err(|e| io(&tmp.join(name), e))?;
            }
            Ok::<_, EngineError>(())
        })();
        if let Err(e) = staged {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(e);
        }

        // the card as the next load finds it: the overlay merged over the saved one, then the token of this state
        let identity_files = (|| {
            if !overlay.is_empty() {
                let path = overlay_path(&image);
                let merged = merge_overlay(std::fs::read(&path).ok(), overlay);
                write_whole(&path, &plusdrive_format::encode_overlay(&merged))
                    .map_err(|e| io(&path, e))?;
            }
            // A workspace mount is a used card from here on: its remount (with this overlay) writes "used", and the key hashes the marker.
            let marker = image.with_file_name(PRIVATE_CARD_MARKER);
            if marker.is_file() {
                write_whole(&marker, b"used").map_err(|e| io(&marker, e))?;
            }
            let token = format!(
                "{:x}",
                Sha256::new()
                    .chain_update(&cf)
                    .chain_update(&dsp)
                    .finalize()
            );
            let path = image.with_file_name(RESUME_KEY);
            write_whole(&path, token[..32].as_bytes()).map_err(|e| io(&path, e))?;
            // what a later load reads to tell this entry from a ready pair, and to say why it missed
            let main = &pair.main_sha;
            let core = sharc_core_identity(&loaded_base);
            let at = tmp.join(MARKER);
            std::fs::write(&at, marker_bytes(&token[..32], main, &core)).map_err(|e| io(&at, e))?;
            Ok::<_, EngineError>(token[..32].to_string())
        })();
        let token = match identity_files {
            Ok(token) => token,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&tmp);
                return Err(e);
            }
        };

        let stem = patched_pair_key(
            &pair.main_sha,
            &pair.image,
            &pair.cold_state,
            Some(&image),
            &pair.stable_extra,
            pair.deliver_exceptions,
            &pair.initial_buttons,
            self.store.format(),
        )
        .map_err(|e| {
            let _ = std::fs::remove_dir_all(&tmp);
            EngineError::io(e)
        })?;
        let dir = root.join(&stem);
        let published = publish_pair(&tmp, &dir)
            .map_err(|e| EngineError::io(format!("publish {}: {e}", dir.display())))?;
        // the same state saved twice is one entry: the second save is a use of it, so the store's LRU keeps it
        self.store.used(&dir);
        self.store.evict_except(&dir);
        // as `state.save`: a run that goes on and one that restores this pair count `elapsed` the same way
        self.rebase_clock();
        Ok(json!({
            "key": stem, "dir": dir.display().to_string(), "published": published, "resume": token,
            "main": pair.main_sha, "core": sharc_core_identity(&loaded_base),
            "cf_bytes": cf.len(), "dsp_bytes": dsp.len(), "overlay_sectors": sectors,
            "digests": digests(&cf, &dsp),
            "icount": icount, "waited_instructions": waited,
            "save_seconds": started.elapsed().as_secs_f64(),
        }))
    }
}

/// SHA-256 of the pair's parts: the ColdFire snapshot, the DSP sidecar whole, and the sidecar's engine state alone (after its
/// 24-byte header of magic, clock and instruction count, which the header fields below report).
pub fn digests(cf: &[u8], dsp: &[u8]) -> Value {
    let hex = |b: &[u8]| format!("{:x}", Sha256::digest(b));
    let field = |at: usize| {
        dsp.get(at..at + 8)
            .map_or(0, |b| u64::from_le_bytes(b.try_into().unwrap()))
    };
    json!({
        "cf": hex(cf), "dsp": hex(dsp), "dsp_state": hex(dsp.get(24..).unwrap_or_default()),
        "dsp_clock": field(8), "dsp_instructions": field(16),
    })
}

/// Write `bytes` to `path` whole: a `.part` file, then a rename.
fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut partial = path.as_os_str().to_owned();
    partial.push(".part");
    let partial = PathBuf::from(partial);
    std::fs::write(&partial, bytes)?;
    std::fs::rename(&partial, path)
}
