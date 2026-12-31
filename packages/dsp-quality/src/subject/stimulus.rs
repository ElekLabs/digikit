//! What sounds during a render: an input for an effect, a note or a looped sine sample for a machine.

use std::f64::consts::TAU;

use crate::plan::Sound;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Stimulus {
    /// Frequency and peak level in dBFS.
    Sine(f64, f64),
    /// A, C and E above 220 Hz.
    Chord,
    /// White noise at -12 dBFS peak.
    Noise,
    Silence,
    Note(u32),
    /// A pool sample holding a sine of this pitch, played at note 60 (machines that play samples).
    SineSample(f64),
}

impl From<Sound> for Stimulus {
    fn from(sound: Sound) -> Self {
        match sound {
            Sound::Sine { hz, dbfs, amp } => Self::Sine(
                hz,
                dbfs.unwrap_or_else(|| 20.0 * amp.unwrap_or(1.0).log10()),
            ),
            Sound::Chord => Self::Chord,
            Sound::Note { note, .. } => Self::Note(note),
            Sound::SineSample { hz } => Self::SineSample(hz),
        }
    }
}

impl Stimulus {
    pub(crate) const EFFECT: [Self; 3] = [
        Self::Sine(220.0, -12.0),
        Self::Sine(1000.0, -12.0),
        Self::Chord,
    ];
    pub(crate) const MACHINE: [Self; 2] = [Self::Note(45), Self::Note(69)];
    pub(crate) const SAMPLER: [Self; 2] = [Self::SineSample(219.0), Self::SineSample(999.0)];

    pub(crate) fn name(self) -> String {
        match self {
            Self::Sine(hz, dbfs) => format!("sine {hz} Hz {dbfs} dBFS"),
            Self::Chord => "chord".into(),
            Self::Noise => "noise".into(),
            Self::Silence => "silence".into(),
            Self::Note(note) => format!("note {note}"),
            Self::SineSample(hz) => format!("sine sample {hz} Hz"),
        }
    }

    /// Sample `n` of an effect's input.
    pub(crate) fn input(self, n: usize) -> f32 {
        let t = n as f64 / 48_000.0;
        let tone = |hz: f64| (TAU * hz * t).sin();
        (match self {
            Self::Sine(hz, dbfs) => 10f64.powf(dbfs / 20.0) * tone(hz),
            Self::Chord => 0.08 * (tone(220.0) + tone(261.63) + tone(329.63)),
            Self::Noise => {
                // a hash of the position, so that every render gets the same noise
                let x = (n as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
                let x = (x ^ (x >> 31)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                0.25 * ((x >> 40) as f64 / f64::from(1 << 23) - 1.0)
            }
            Self::Silence | Self::Note(_) | Self::SineSample(_) => 0.0,
        }) as f32
    }
}
