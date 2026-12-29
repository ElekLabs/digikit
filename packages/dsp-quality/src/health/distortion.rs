//! THD+N of an effect at 997 Hz, and the energy that is no harmonic of the tone (aliases among it) at several levels and pitches.

use super::{Check, Plan, Reading, settings};
use crate::{
    measure::Spectrum,
    subject::{Drive, Kind, Stimulus, Subject},
};

const BLOCKS: usize = 1500;
/// Clear of the onset; the spectrum takes the 0.68 s from here.
const FROM: usize = 9600;

fn hz_of(note: u32) -> f64 {
    440.0 * 2f64.powf((f64::from(note) - 69.0) / 12.0)
}

/// The sounds and the pitch each one asks for.
fn sounds(subject: &dyn Subject, quick: bool) -> Vec<(Stimulus, f64)> {
    let pitches: &[f64] = if quick {
        &[997.0, 9999.0]
    } else {
        &[997.0, 4999.0, 9999.0]
    };
    match subject.kind() {
        Kind::Effect => {
            let levels: &[f64] = if quick {
                &[-1.0]
            } else {
                &[-24.0, -12.0, -1.0]
            };
            pitches
                .iter()
                .flat_map(|&hz| levels.iter().map(move |&db| (Stimulus::Sine(hz, db), hz)))
                .collect()
        }
        Kind::Machine if matches!(subject.stimuli()[0], Stimulus::SineSample(_)) => pitches
            .iter()
            .map(|&hz| (Stimulus::SineSample(hz), hz))
            .collect(),
        Kind::Machine => [57, 93, 105]
            .into_iter()
            .map(|note| (Stimulus::Note(note), hz_of(note)))
            .collect(),
    }
}

/// The pitch the harmonics are counted from: the asked one, or that of the strongest tone when the module moved it.
fn fundamental(spectrum: &Spectrum, asked: f64) -> f64 {
    let found = spectrum.strongest();
    let harmonic = (found / asked).round().max(1.0);
    if (found / (harmonic * asked) - 1.0).abs() < 0.02 {
        found / harmonic
    } else {
        found
    }
}

pub(super) fn check(subject: &dyn Subject, plan: &Plan) -> Result<Vec<Reading>, String> {
    let kind = subject.kind();
    let spectrum = |stimulus, values: &[f64]| -> Result<_, String> {
        let y = subject.render(
            stimulus,
            &Drive {
                blocks: BLOCKS,
                settings: values,
                triggers: &[0],
                ..Drive::default()
            },
        )?;
        Ok(y.iter()
            .filter_map(|channel| Spectrum::of(&channel[FROM..]))
            .collect::<Vec<_>>())
    };
    let mut out = Vec::new();
    for (setting, values) in settings(subject, plan) {
        for (stimulus, asked) in sounds(subject, plan.quick) {
            // the channel with the most of it counts
            let found = spectrum(stimulus, &values)?
                .iter()
                .map(|found| {
                    let base = fundamental(found, asked);
                    (found.inharmonic_db(base), base)
                })
                .max_by(|a, b| a.0.total_cmp(&b.0));
            let Some((level, base)) = found else {
                continue;
            };
            let moved = if (base / asked - 1.0).abs() > 0.02 {
                format!(", tone at {base:.0} Hz")
            } else {
                String::new()
            };
            out.push(Reading::new(
                plan,
                kind,
                Check::Aliasing,
                format!("{}, {setting}{moved}", stimulus.name()),
                format!("{level:.0} dB"),
                level,
            ));
        }
        if kind == Kind::Effect {
            let levels: &[f64] = if plan.quick { &[-1.0] } else { &[-20.0, -1.0] };
            for &dbfs in levels {
                let stimulus = Stimulus::Sine(997.0, dbfs);
                let found = spectrum(stimulus, &values)?;
                let Some(level) = found.iter().map(Spectrum::thd_n_db).reduce(f64::max) else {
                    continue;
                };
                out.push(Reading::new(
                    plan,
                    kind,
                    Check::Thd,
                    format!("{}, {setting}", stimulus.name()),
                    format!("{level:.0} dB"),
                    level,
                ));
            }
        }
    }
    Ok(out)
}
