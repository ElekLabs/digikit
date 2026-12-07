//! The key of a ready pair (patched image and SHARC state) and the identity texts it hashes.

#[cfg(feature = "sharc")]
use std::path::Path;

#[cfg(feature = "sharc")]
use crate::card_identity::card_identity;

/// What identifies the generated SHARC core a coupled session of the firmware `base_sha` runs: its image, the digest of the
/// sources it was transpiled from and its generator version (`none` when no core library is named or the firmware has no DSP
/// profile; the boot then fails on its own).
#[cfg(feature = "sharc")]
pub fn sharc_core_identity(base_sha: &str) -> String {
    let Ok(registry) = plusdrive_format::device_profile::Registry::load() else {
        return "none".into();
    };
    let Ok((device, firmware)) = registry.identify(base_sha) else {
        return "none".into();
    };
    let Some(dsp) = &firmware.dsp else {
        return "none".into();
    };
    match sharc_peer::dsp_core::core_for_device(&device.short, &dsp.image) {
        Ok(core) => core_identity_text(
            core.image,
            core.image_sha256,
            core.core_sha256,
            core.generator_version,
        ),
        Err(_) => "none".into(),
    }
}

/// The identity text of a core: the key part of the coupled pair.
#[cfg(feature = "sharc")]
fn core_identity_text(image: &str, image_sha: &str, core_sha: &str, generator: u32) -> String {
    format!("{image}:{image_sha}:{core_sha}:{generator}")
}

/// The file name stem of the ready pair of a (MAIN, DSP inputs, card): the
/// SHA-256 of the MAIN digest, of the DSP image and selected startup state, and
/// of the card file's identity and its saved overlay.
#[cfg(feature = "sharc")]
pub fn patched_pair_key(
    main_sha: &str,
    image: &Path,
    cold_state: &Path,
    card: Option<&Path>,
    extra: &[u8],
    deliver_exceptions: bool,
    initial_buttons: &[(u8, bool)],
    snapshot_format: u32,
) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    hash.update(main_sha.as_bytes());
    // a bump of the host-side snapshot format leaves the stored pairs unreachable (finding 186)
    hash.update(format!("snapshot-format:{snapshot_format}:").as_bytes());
    // what else the cold boot started from: the DSP section it ran with, the card writes of a soft reset
    hash.update(extra);
    // False retains the existing key. A guest-handler boot must not reuse a fatal-exception boot's pair.
    if deliver_exceptions {
        hash.update(b"deliver-exceptions:");
    }
    if !initial_buttons.is_empty() {
        hash.update(b"initial-buttons:");
        hash.update((initial_buttons.len() as u32).to_be_bytes());
        for &(code, down) in initial_buttons {
            hash.update([code, u8::from(down)]);
        }
    }
    for path in [image, cold_state] {
        let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        hash.update(Sha256::digest(&data));
    }
    if let Some(card) = card {
        let identity = card_identity(card)
            .ok_or_else(|| format!("{}: cannot read card metadata", card.display()))?;
        hash.update(identity.as_bytes());
    }
    let key = format!("{:x}", hash.finalize());
    Ok(format!(
        "{}-{}",
        &main_sha[..16.min(main_sha.len())],
        &key[..16]
    ))
}

#[cfg(test)]
mod tests;
