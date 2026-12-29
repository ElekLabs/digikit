//! What sounds while a knob moves: an input for an effect, a note or a looped sine sample for a machine.

use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug)]
pub(super) enum Stimulus {
    Sine(f64),
    /// A, C and E above 220 Hz.
    Chord,
    Note(u32),
    /// A pool sample holding a sine of this pitch, played at note 60 (machines that play samples).
    SineSample(f64),
}

impl Stimulus {
    pub(super) const EFFECT: [Self; 3] = [Self::Sine(220.0), Self::Sine(1000.0), Self::Chord];
    pub(super) const MACHINE: [Self; 2] = [Self::Note(45), Self::Note(69)];
    pub(super) const SAMPLER: [Self; 2] = [Self::SineSample(219.0), Self::SineSample(999.0)];

    pub(super) fn name(self) -> String {
        match self {
            Self::Sine(hz) => format!("sine {hz} Hz"),
            Self::Chord => "chord".into(),
            Self::Note(note) => format!("note {note}"),
            Self::SineSample(hz) => format!("sine sample {hz} Hz"),
        }
    }

    /// Sample `n` of an effect's input: -12 dBFS at the peak.
    pub(super) fn input(self, n: usize) -> f32 {
        let t = n as f64 / 48_000.0;
        let tone = |hz: f64| (TAU * hz * t).sin();
        (match self {
            Self::Sine(hz) => 0.25 * tone(hz),
            Self::Chord => 0.08 * (tone(220.0) + tone(261.63) + tone(329.63)),
            Self::Note(_) | Self::SineSample(_) => 0.0,
        }) as f32
    }
}
