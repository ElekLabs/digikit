//! What the plumbing hands the engine for one firmware or card load: the audio inputs it resolved, the DSP choice and the
//! playback flag. The engine never resolves audio inputs itself (that reads `SOURCE.json` and the host's resolver, which are
//! plumbing); it keeps the choice in force and builds runtimes from it.

use std::path::PathBuf;

use digi_coupled::AudioOptions;
use emmc_card::Card;

use super::*;

/// The outcome of resolving the audio inputs for a base image: the options to use, or why none can be. The plumbing turns
/// `unavailable` into the `audio.unavailable` event.
pub(crate) struct AudioChoice {
    options: Option<AudioOptions>,
    unavailable: Option<String>,
}

impl AudioChoice {
    pub(crate) fn found(options: AudioOptions) -> Self {
        Self {
            options: Some(options),
            unavailable: None,
        }
    }

    pub(crate) fn none() -> Self {
        Self {
            options: None,
            unavailable: None,
        }
    }

    pub(crate) fn unavailable(reason: String) -> Self {
        Self {
            options: None,
            unavailable: Some(reason),
        }
    }

    /// Why the host's resolver refused, when it did.
    pub(crate) fn reason(&self) -> Option<&str> {
        self.unavailable.as_deref()
    }

    pub(crate) fn into_options(self) -> Option<AudioOptions> {
        self.options
    }
}

/// The inputs of one load, by value so a worker thread can own a copy.
#[derive(Clone)]
pub(crate) struct LoadOptions {
    audio: Option<AudioOptions>,
    dsp: bool,
    playback: bool,
}

impl LoadOptions {
    pub(crate) fn audio(&self) -> Option<&AudioOptions> {
        self.audio.as_ref()
    }

    /// The same options with the ready state of a card (its snapshot and DSP state) in place of the launch ones.
    pub(in crate::engine) fn with_ready_state(mut self, snapshot: PathBuf, state: PathBuf) -> Self {
        if let Some(audio) = self.audio.as_mut() {
            audio.snapshot = snapshot;
            audio.state = state;
        }
        self
    }

    /// Whether the DSP choice is on: a device with a second CPU runs its program, and a patched MAIN's boot cache does not apply.
    pub(crate) fn dsp(&self) -> bool {
        self.dsp
    }

    /// The audio inputs are the zero-DSP timing model.
    pub(crate) fn zero(&self) -> bool {
        self.audio.as_ref().is_some_and(|audio| audio.zero)
    }

    /// Host playback of a runtime built without DSP audio: the audio options' flag when there are some, else the host's.
    pub(in crate::engine) fn patched_playback(&self) -> bool {
        self.audio
            .as_ref()
            .map_or(self.playback, |audio| audio.playback)
    }

    /// Build a runtime of the firmware `bytes` on `card`; `relax_fs` skips the boot-time filesystem check (a used card).
    pub(crate) fn runtime(
        &self,
        bytes: &[u8],
        card: Option<Card>,
        relax_fs: bool,
    ) -> Result<Runtime, String> {
        let mut runtime =
            Runtime::with_host_playback(bytes, card, self.audio.as_ref(), self.playback)?;
        if relax_fs {
            runtime.relax_fs_check();
        }
        Ok(runtime)
    }
}

impl Engine {
    /// The audio inputs in force: a loaded card's own ready state replaces the launch options' until a firmware is loaded without
    /// a card.
    pub(crate) fn audio(&self) -> Option<&AudioOptions> {
        self.audio.as_ref()
    }

    /// Put the audio inputs in force (`None`: ColdFire only).
    pub(in crate::engine) fn set_audio(&mut self, audio: Option<AudioOptions>) {
        self.audio = audio;
    }

    /// The inputs of a load now: the audio in force, the DSP choice and host playback.
    pub(crate) fn load_options(&self) -> LoadOptions {
        LoadOptions {
            audio: self.audio.clone(),
            dsp: self.dsp,
            playback: self.pacing.playback(),
        }
    }
}
