//! What the plumbing hands the engine for one firmware or card load: the audio inputs it resolved, the DSP choice and the
//! playback flag. The engine never resolves audio inputs itself (that reads `SOURCE.json` and the host's resolver, which are
//! plumbing); it keeps the choice in force and builds runtimes from it.

use std::path::PathBuf;

use digi_coupled::{AudioMode, AudioOptions, DspMode};
use emmc_card::Card;

use super::*;

/// The outcome of resolving the audio inputs for a base image: the options to use, or why none can be. The plumbing turns
/// `unavailable` into the `audio.unavailable` event.
pub struct AudioChoice {
    options: Option<AudioOptions>,
    unavailable: Option<String>,
}

impl AudioChoice {
    pub fn found(options: AudioOptions) -> Self {
        Self {
            options: Some(options),
            unavailable: None,
        }
    }

    pub fn none() -> Self {
        Self {
            options: None,
            unavailable: None,
        }
    }

    pub fn unavailable(reason: String) -> Self {
        Self {
            options: None,
            unavailable: Some(reason),
        }
    }

    /// Why the host's resolver refused, when it did.
    pub fn reason(&self) -> Option<&str> {
        self.unavailable.as_deref()
    }

    pub fn into_options(self) -> Option<AudioOptions> {
        self.options
    }
}

/// The audio inputs a launcher names on its command line, and the defaults the engine fills in for what it leaves out.
pub struct LaunchAudio {
    pub image: PathBuf,
    pub state: PathBuf,
    pub snapshot: PathBuf,
    pub dsp_patch: Option<PathBuf>,
    /// Seconds of audio buffered before playback (default none).
    pub buffer_seconds: Option<f64>,
    pub audio_mode: Option<AudioMode>,
    /// False with `--no-audio`.
    pub playback: bool,
    /// The ready inputs follow the firmware's device profile (`--auto-coupled`).
    pub automatic: bool,
    /// The stock firmware the inputs were made for (`--audio-profile-syx`; default `$DIGI_EMU_SYX`, else the DN2 1.12 image).
    pub profile_syx: Option<PathBuf>,
}

impl LaunchAudio {
    /// The zero-DSP timing model: only a ColdFire snapshot.
    pub fn zero(snapshot: PathBuf) -> AudioOptions {
        AudioOptions {
            snapshot,
            dsp: DspMode::Zero,
            ..Default::default()
        }
    }

    /// The link responder: no snapshot of its own (a patched load makes the ready state).
    pub fn link() -> AudioOptions {
        AudioOptions {
            dsp: DspMode::Link,
            ..Default::default()
        }
    }

    /// The coupled audio options with the launch defaults: no link timing, no buffer, the default audio mode.
    pub fn coupled(self) -> AudioOptions {
        AudioOptions {
            image: self.image,
            state: self.state,
            snapshot: self.snapshot,
            buffer_seconds: self.buffer_seconds.unwrap_or(0.0),
            playback: self.playback,
            automatic: self.automatic,
            expected_syx: if self.automatic {
                Some(self.profile_syx.unwrap_or_else(|| {
                    std::env::var_os("DIGI_EMU_SYX")
                        .map(PathBuf::from)
                        .unwrap_or_else(|| PathBuf::from("firmware/Digitone_II_OS1.12.syx"))
                }))
            } else {
                None
            },
            link_timing: false,
            audio_mode: self.audio_mode.unwrap_or_default(),
            dsp_patch: self.dsp_patch,
            dsp: DspMode::Sharc,
        }
    }

    /// The ready inputs of another device: the primary's playback settings, the profile check on the firmware they were made for.
    pub fn alternate(
        primary: &AudioOptions,
        image: PathBuf,
        state: PathBuf,
        snapshot: PathBuf,
        syx: PathBuf,
    ) -> AudioOptions {
        AudioOptions {
            image,
            state,
            snapshot,
            automatic: true,
            expected_syx: Some(syx),
            dsp_patch: None,
            ..primary.clone()
        }
    }
}

/// The inputs of one load, by value so a worker thread can own a copy.
#[derive(Clone)]
pub struct LoadOptions {
    audio: Option<AudioOptions>,
    dsp: bool,
    playback: bool,
}

impl LoadOptions {
    pub fn audio(&self) -> Option<&AudioOptions> {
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
    pub fn dsp(&self) -> bool {
        self.dsp
    }

    /// What answers the DSP side: the audio options' mode, the SHARC+ engine without them.
    pub fn dsp_mode(&self) -> DspMode {
        self.audio
            .as_ref()
            .map(|audio| audio.dsp)
            .unwrap_or_default()
    }

    /// Host playback of a runtime built without DSP audio: the audio options' flag when there are some, else the host's.
    pub(in crate::engine) fn patched_playback(&self) -> bool {
        self.audio
            .as_ref()
            .map_or(self.playback, |audio| audio.playback)
    }

    /// Build a runtime of the firmware `bytes` on `card`; `relax_fs` skips the boot-time filesystem check (a used card).
    pub fn runtime(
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
    pub fn audio(&self) -> Option<&AudioOptions> {
        self.audio.as_ref()
    }

    /// Put the audio inputs in force (`None`: ColdFire only).
    pub(in crate::engine) fn set_audio(&mut self, audio: Option<AudioOptions>) {
        self.audio = audio;
    }

    /// The inputs of a load now: the audio in force, the DSP choice and host playback.
    pub fn load_options(&self) -> LoadOptions {
        LoadOptions {
            audio: self.audio.clone(),
            dsp: self.dsp,
            playback: self.pacing.playback(),
        }
    }
}
