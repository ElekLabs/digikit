//! The identity of a card image and the snapshot key built from it.

use std::path::Path;

use crate::{cards, overlay::overlay_path, resume::resume_token};

/// The identity of a card for snapshot keys: its content id, its length and the SHA-256 of its saved overlay (`overlay.bin`, "-"
/// without one). `None` when the card file's metadata cannot be read.
/// The content id is the text of `card.key` next to the image. The card builder writes it (`tests/regression/runtime/card-cache.ts`):
/// it is derived from the inputs that make the card, so the same card in two worktrees gives the same key without hashing its bytes.
/// A card without `card.key` (a desktop card, a custom image) falls back to its path and mtime with a `p:` prefix. Such an entry
/// never matches in another worktree: it can miss, never restore a wrong state.
pub fn card_identity(card: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    let meta = std::fs::metadata(card).ok()?;
    let overlay = std::fs::read(overlay_path(card))
        .map_or_else(|_| "-".to_string(), |b| format!("{:x}", Sha256::digest(&b)));
    let content = match std::fs::read_to_string(card.with_file_name("card.key")) {
        Ok(id) if !id.trim().is_empty() => format!("k:{}", id.trim()),
        _ => {
            let modified = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            format!("p:{}:{modified}", card.display())
        }
    };
    let private = cards::private_card(card).map_or("", |used| {
        if used {
            ":session-used"
        } else {
            ":session-fresh"
        }
    });
    // A checkpoint (`resume.rs`) names its saved running state here, so it never replaces the ready pair of the same card.
    let resume =
        resume_token(card).map_or_else(String::new, |t| format!(":resume-{t}"));
    Some(format!(
        "{content}:{}:{overlay}{private}{resume}",
        meta.len()
    ))
}

/// The file name suffix of a ColdFire-only ready state for `card` (empty without a card): the card file's identity and its saved
/// overlay, and the readiness contract the boot ran with.
pub fn card_snapshot_key(card: Option<&Path>, relax_fs: bool) -> String {
    use sha2::{Digest, Sha256};
    let Some(card) = card else {
        return String::new();
    };
    let mut hash = Sha256::new();
    if let Some(identity) = card_identity(card) {
        hash.update(format!("{identity}:{relax_fs}").as_bytes());
    }
    format!("-{:x}", hash.finalize())[..17].to_string()
}

#[cfg(test)]
mod tests;
