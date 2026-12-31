//! Loudness, true peak, clipping and DC with the input playing or the note held.

use super::{Check, Plan, Reading, settings};
use crate::{
    measure::{db, dc, loudness, peak, rms, true_peak},
    result::State,
    subject::{Drive, Kind, Subject},
};

/// A sample at or over full scale is clipped.
const FULL_SCALE: f32 = 1.0;
/// 1 s.
const BLOCKS: usize = 1500;
/// Said in place of a loudness.
const NO_LOUDNESS: &str = "not measured: silent, not finite or under 400 ms";

pub(super) fn check(subject: &dyn Subject, plan: &Plan) -> Result<Vec<Reading>, String> {
    let kind = subject.kind();
    let mut out = Vec::new();
    let sounds = subject.stimuli();
    let first = if plan.quick { sounds.len() - 1 } else { 0 };
    for &stimulus in &sounds[first..] {
        let input: Vec<f32> = (0..BLOCKS * 32).map(|n| stimulus.input(n)).collect();
        let input = loudness(&[input.clone(), input]);
        for (setting, values) in settings(subject, plan) {
            let y = subject.render(
                stimulus,
                &Drive {
                    blocks: BLOCKS,
                    settings: &values,
                    triggers: &[0],
                    ..Drive::default()
                },
            )?;
            let on = format!("{}, {setting}", stimulus.name());
            let reading =
                |check, value: String, rank| Reading::new(plan, check, on.clone(), value, rank);
            // a mono output is heard on both sides
            let both = if y.len() == 1 {
                vec![y[0].clone(), y[0].clone()]
            } else {
                y.clone()
            };
            out.push(match loudness(&both) {
                Some(lufs) => {
                    let (value, rank) = match (kind, input) {
                        (Kind::Effect, Some(input)) => (
                            format!("{lufs:.1} LUFS ({:+.1} LU)", lufs - input),
                            lufs - input,
                        ),
                        _ => (format!("{lufs:.1} LUFS"), lufs),
                    };
                    reading(Check::Level, value, rank.abs())
                }
                None => reading(Check::Level, NO_LOUDNESS.into(), 0.0).state(State::NotMeasured),
            });
            let top = y.iter().map(|c| db(true_peak(c))).fold(-100.0, f64::max);
            let at = y[0]
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .map_or(0, |(i, _)| i);
            out.push(reading(Check::TruePeak, format!("{top:.1} dBTP"), top));
            let clipped = y.iter().flatten().filter(|v| v.abs() >= FULL_SCALE).count();
            let not_finite = y.iter().flatten().filter(|v| !v.is_finite()).count();
            let value = if not_finite > 0 {
                format!("{not_finite} not finite")
            } else {
                format!("{clipped} samples")
            };
            out.push(
                reading(Check::Clipping, value, (clipped + not_finite) as f64).heard_at(&y, at),
            );
            // over the last half, clear of the onset
            let offset = y
                .iter()
                .map(|c| {
                    let part = &c[c.len() / 2..];
                    (
                        dc(part).abs(),
                        dc(part).abs() / rms(part).max(1e-9),
                        peak(part),
                    )
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap_or_default();
            let level = db(offset.0);
            out.push(
                reading(Check::Dc, format!("{level:.0} dBFS"), level)
                    .share(offset.1)
                    .heard_at(&y, y[0].len() - 1),
            );
        }
    }
    Ok(out)
}
