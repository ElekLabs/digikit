//! PCM planes and records published through the sample pool's rig setup.

use super::{MachineRig, placement::MachineBuild};
pub(super) const PLANE_L: u32 = 0x200f0000 / 4;
pub(super) const PLANE_R: u32 = 0x200f8000 / 4;
pub(super) const TOKEN: u32 = 7;

#[allow(clippy::too_many_arguments)]
pub(crate) fn publish(
    rig: &mut MachineRig<'_>,
    records_word: u32,
    index: u32,
    rate: u32,
    channels: u32,
    token: u32,
    left: &[u16],
    right: &[u16],
    plane_l: u32,
    plane_r: u32,
) {
    for (samples, plane) in [(left, plane_l), (right, plane_r)] {
        for (i, pair) in samples.chunks(2).enumerate() {
            let low = u32::from(pair[0]);
            let high = u32::from(pair.get(1).copied().unwrap_or(0));
            rig.poke(plane + i as u32, low | (high << 16));
        }
    }
    let rec = records_word + 8 * index;
    let base_r = if channels == 1 { plane_l } else { plane_r };
    let record = [
        0,
        token,
        left.len() as u32,
        rate,
        channels,
        1,
        plane_l,
        base_r,
    ];
    for (i, word) in record.into_iter().enumerate() {
        rig.poke(rec + i as u32, word);
    }
    rig.poke(rec, 1); // ready last
}

/// The frames of [`sine_sample`]: one third of a second, which fills a plane of the pool.
const SINE_FRAMES: u32 = 16_000;

/// Publish a mono sine at pool index 0, rounded to whole periods so that it can repeat without a step.
pub(crate) fn sine_sample(
    rig: &mut MachineRig<'_>,
    built: &MachineBuild,
    symbol: &str,
    hz: f64,
) -> Result<(), String> {
    let records = *built
        .data
        .get(symbol)
        .ok_or_else(|| format!("No sample-pool data symbol {symbol}."))?
        / 4;
    let cycles = (hz * f64::from(SINE_FRAMES) / 48_000.0).round();
    let sample: Vec<u16> = (0..SINE_FRAMES)
        .map(|i| {
            let phase = std::f64::consts::TAU * cycles * f64::from(i) / f64::from(SINE_FRAMES);
            (phase.sin() * 0.5 * f64::from(i16::MAX)).round() as i16 as u16
        })
        .collect();
    publish(
        rig, records, 0, 48_000, 1, TOKEN, &sample, &sample, PLANE_L, PLANE_R,
    );
    Ok(())
}

