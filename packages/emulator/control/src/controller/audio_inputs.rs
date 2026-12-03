//! The launch audio inputs of a device: which ones belong to a base image, and what a first coupled load takes from a stock base.

use super::*;

/// SHA-256 of the .syx the ready inputs of `audio` were made for: `SOURCE.json` next to the DSP image, else the file `expected_syx`.
pub(super) fn ready_inputs_sha(audio: &AudioOptions) -> Option<String> {
    let source = audio
        .image
        .parent()
        .and_then(|dir| std::fs::read_to_string(dir.join("SOURCE.json")).ok())
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|v| v["syx_sha256"].as_str().map(str::to_string));
    source.or_else(|| {
        let bytes = std::fs::read(audio.expected_syx.as_ref()?).ok()?;
        Some(cards::sha256_hex(&bytes))
    })
}

/// A first patched coupled load has no retained stock bytes for its DSP diff. Use only the configured
/// automatic profile's explicit stock path, and validate its identity before the existing loader sees it.
pub(super) fn first_coupled_stock_base(
    audio: Option<&AudioOptions>,
    base_sha: &str,
) -> Result<Option<Vec<u8>>, String> {
    let Some(audio) = audio.filter(|a| a.automatic && !a.zero) else {
        return Ok(None);
    };
    let path = audio
        .expected_syx
        .as_ref()
        .ok_or("first patched coupled load requires an explicit stock profile")?;
    let bytes = std::fs::read(path).map_err(|e| {
        format!(
            "cannot read first coupled stock profile {}: {e}",
            path.display()
        )
    })?;
    if firmware::sha256_hex(&bytes) != base_sha {
        return Err(format!(
            "first coupled stock profile {} does not match declared base_sha256 {base_sha}",
            path.display()
        ));
    }
    Ok(Some(bytes))
}

#[cfg(test)]
mod tests;
