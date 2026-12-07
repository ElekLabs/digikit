//! The saved card overlay: where it lives, whether a card carries it, setting it aside and merging a session's writes into it.

use std::path::{Path, PathBuf};

use emmc_card::Card;

use crate::apply_overlay_sectors;

/// Where a card image keeps the firmware's writes between sessions.
pub fn overlay_path(image: &Path) -> PathBuf {
    image.with_file_name("overlay.bin")
}

/// Rename the saved overlay of `image` to `overlay.bin.set-aside-<ms since the epoch>` beside it; its new path, or `None` when
/// there is none. The card key hashes the overlay file, so the next load keys as a card without one.
pub fn set_aside_overlay(image: &Path) -> std::io::Result<Option<PathBuf>> {
    let path = overlay_path(image);
    if !path.is_file() {
        return Ok(None);
    }
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let aside = path.with_file_name(format!("overlay.bin.set-aside-{ms}"));
    std::fs::rename(&path, &aside)?;
    Ok(Some(aside))
}

/// Put the writes a synced session saved next to `image` (`overlay.bin`) back on a fresh card. A damaged or
/// foreign file is ignored with a message. A ready snapshot restored afterwards brings its own overlay.
pub fn apply_saved_overlay(card: &mut Card, image: &Path) {
    let path = overlay_path(image);
    let Ok(bytes) = std::fs::read(&path) else {
        return;
    };
    let result = plusdrive_format::parse_overlay(&bytes)
        .map_err(|e| e.to_string())
        .and_then(|sectors| apply_overlay_sectors(card, &sectors));
    if let Err(error) = result {
        eprintln!("card: ignoring {}: {error}", path.display());
    }
}

/// A digest of an overlay, for the key of a cached cold boot that started from it.
#[cfg(feature = "sharc")]
pub fn overlay_digest(sectors: &[emmc_card::CardOverlaySector]) -> Vec<u8> {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    for s in sectors {
        hash.update(s.sector.to_le_bytes());
        hash.update(&s.written);
        hash.update(&s.data);
    }
    hash.finalize().to_vec()
}

/// `newer` laid over the writes of an older `overlay.bin` (byte by byte, by mask).
pub fn merge_overlay(
    older: Option<Vec<u8>>,
    newer: Vec<emmc_card::CardOverlaySector>,
) -> Vec<emmc_card::CardOverlaySector> {
    let mut sectors: std::collections::BTreeMap<u64, emmc_card::CardOverlaySector> = older
        .and_then(|bytes| plusdrive_format::parse_overlay(&bytes).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|s| (s.sector, s))
        .collect();
    for new in newer {
        match sectors.get_mut(&new.sector) {
            Some(old) => {
                for i in 0..512 {
                    if new.written[i / 8] & (1 << (i % 8)) != 0 {
                        old.written[i / 8] |= 1 << (i % 8);
                        old.data[i] = new.data[i];
                    }
                }
            }
            None => {
                sectors.insert(new.sector, new);
            }
        }
    }
    sectors.into_values().collect()
}
