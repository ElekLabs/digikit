use std::f64::consts::TAU;

use super::{Plan, Reading, distortion, retrigger};
use crate::control::Control;
use crate::subject::{Drive, Kind, Knob, Stimulus, Subject};

static CONTROL: Control = Control::new();

const PLAN: Plan = Plan {
    module: "m",
    device: "d",
    quick: true,
    threads: 1,
    control: &CONTROL,
};

fn tone(n: usize, hz: f64) -> f64 {
    (TAU * hz * n as f64 / 48_000.0).sin()
}

/// An effect that passes its left input and clips its right one.
struct RightClips;

impl Subject for RightClips {
    fn kind(&self) -> Kind {
        Kind::Effect
    }

    fn knobs(&self) -> &[Knob] {
        &[]
    }

    fn stimuli(&self) -> &[Stimulus] {
        &[Stimulus::Chord]
    }

    fn render(&self, stimulus: Stimulus, drive: &Drive) -> Result<Vec<Vec<f32>>, String> {
        let left: Vec<f32> = (0..drive.blocks * 32).map(|n| stimulus.input(n)).collect();
        let right = left.iter().map(|v| v.clamp(-0.5, 0.5)).collect();
        Ok(vec![left, right])
    }
}

/// A machine that restarts only after a release, and then in its right channel only.
struct GatedVoice;

impl Subject for GatedVoice {
    fn kind(&self) -> Kind {
        Kind::Machine
    }

    fn knobs(&self) -> &[Knob] {
        &[]
    }

    fn stimuli(&self) -> &[Stimulus] {
        &[Stimulus::Note(69)]
    }

    fn render(&self, _: Stimulus, drive: &Drive) -> Result<Vec<Vec<f32>>, String> {
        let (mut left, mut right) = (Vec::new(), Vec::new());
        let mut since = 0;
        for k in 0..drive.blocks {
            let restarted = drive.gate && drive.triggers.contains(&k);
            for i in 0..32 {
                let n = k * 32 + i;
                if restarted && i == 0 {
                    since = n;
                }
                left.push((0.3 * tone(n, 441.0)) as f32);
                right.push((0.3 * tone(n - since, 441.0)) as f32);
            }
        }
        Ok(vec![left, right])
    }
}

fn worst(readings: &[Reading]) -> f64 {
    readings.iter().map(|r| r.rank).fold(f64::MIN, f64::max)
}

#[test]
fn distortion_on_the_right_channel_alone_is_reported() {
    let found = distortion::check(&RightClips, &PLAN).unwrap();
    assert!(worst(&found) > -30.0, "{}", worst(&found));
}

#[test]
fn a_voice_is_struck_again_as_a_sequencer_does_and_both_channels_count() {
    let found = retrigger::check(&GatedVoice, &PLAN).unwrap();
    assert!(worst(&found) > 6.0, "{}", worst(&found));
}
