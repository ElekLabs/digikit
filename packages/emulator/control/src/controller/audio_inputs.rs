//! The launch audio inputs of a device: which ones belong to a base image, and what a first coupled load takes from a stock base.

use super::*;

/// SHA-256 of the .syx the ready inputs of `audio` were made for: `SOURCE.json` next to the DSP image, else the file `expected_syx`.
fn ready_inputs_sha(audio: &AudioOptions) -> Option<String> {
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

impl Controller {
    /// The launch audio inputs of the device whose firmware has SHA-256 `base_sha` (the stock image a patched one is made from): the
    /// default or the alternate whose ready inputs were made for it, else the default (which then reports why it cannot be used).
    /// The plumbing resolves; the engine is handed the choice.
    fn resolve_audio(&self, base_sha: &str) -> AudioChoice {
        if let Some(resolver) = &self.audio_resolver {
            return match resolver(base_sha) {
                Ok(options) => AudioChoice::found(options),
                Err(reason) => AudioChoice::unavailable(reason),
            };
        }
        let default = self.audio_default.as_ref();
        default
            .into_iter()
            .chain(self.audio_alt.iter())
            .find(|a| ready_inputs_sha(a).is_some_and(|sha| sha == base_sha))
            .or(default)
            .cloned()
            .map_or_else(AudioChoice::none, AudioChoice::found)
    }

    /// The audio options for `base_sha`; a host that cannot supply them is reported as the `audio.unavailable` event.
    pub(super) fn audio_for_base(&self, base_sha: &str) -> Option<AudioOptions> {
        let choice = self.resolve_audio(base_sha);
        if let Some(reason) = choice.reason() {
            self.emit(EngineEvent::AudioUnavailable {
                reason: reason.to_string(),
            });
        }
        choice.into_options()
    }
}

#[cfg(test)]
mod tests;
