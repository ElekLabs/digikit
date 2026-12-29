//! The manifest of one capture and the sound it names.

use std::{fs, path::Path};

use dksample::{WavLimits, read_wav};
use serde::Deserialize;

use super::super::course::BLOCK;

#[derive(Clone, Deserialize)]
pub(crate) struct Capture {
    /// Device and firmware version.
    pub(crate) device: String,
    pub(crate) knob: String,
    /// How the value was changed: `knob` or `midi`.
    pub(crate) how: String,
    pub(crate) stimulus: String,
    pub(crate) pitch: bool,
    pub(crate) struck: bool,
    /// A stereo WAV file beside the manifest, with the knob moving.
    pub(crate) wav: String,
    /// The same with the knob left at its start, when recorded: without it nothing says that a knob has no effect.
    #[serde(default)]
    pub(crate) still: Option<String>,
    /// The knob position (0 to 1) read back in each 32 samples; empty when it cannot be read.
    pub(crate) positions: Vec<f64>,
    /// The blocks in which a note starts.
    pub(crate) triggers: Vec<usize>,
    /// Why moving the knob makes new sound by design, so that it does not count towards a limit.
    #[serde(default)]
    pub(crate) adds_sound: Option<String>,
}

/// The channels of a WAV beside the manifest, cut to `blocks`. A recording may end a little early; it is not filled with silence,
/// which would be heard as a click.
pub(super) fn channels(dir: &Path, file: &str, blocks: usize) -> Result<Vec<Vec<f32>>, String> {
    let path = dir.join(file);
    let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (rate, channels) = read_wav(&bytes, &WavLimits::default())
        .map_err(|e| format!("{}: {e:?}", path.display()))?;
    if rate != 48_000 {
        return Err(format!("{}: {rate} Hz, not 48000", path.display()));
    }
    let samples = blocks * BLOCK;
    channels
        .into_iter()
        .map(|channel| {
            // the recorder stops after the course: a short recording lost its end
            if channel.len() + BLOCK * 100 < samples {
                return Err(format!(
                    "{}: {} samples, {samples} expected",
                    path.display(),
                    channel.len()
                ));
            }
            let mut out: Vec<f32> = channel.into_iter().map(|v| v as f32).collect();
            out.truncate(samples);
            Ok(out)
        })
        .collect()
}
