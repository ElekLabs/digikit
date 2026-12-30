//! A likely fault: its numbers, a picture and players.

use std::{fmt::Write, path::Path};

use super::{media::player, picture};
use crate::{
    audio::wav,
    health::{Check, Reading},
    measure::{rms, without},
    motion::{Row, Take},
    output::publish,
};

/// What a player of the page holds of a take: 1 s around the worst place.
const EXCERPT: usize = 48_000;

fn section(module: &str, title: &str, text: &str, players: &str, picture: &str) -> String {
    format!(
        "<section><h3>{module}: {title}</h3><p>{text}</p><div class=\"players\">{players}</div>{picture}</section>"
    )
}

pub(super) fn knob(
    out: &Path,
    index: usize,
    row: &Row,
    path: &str,
    take: &Take,
) -> Result<String, String> {
    let recording = &take.recording;
    let signal = &recording.channels[row.channel];
    let left = &take.residuals[row.channel];
    let still = take.still.get(row.channel);
    let motion = recording.motion(row.kind);
    let faults = row.faults.ok_or("an example without measures")?;
    let check = if row.dropout() {
        Check::Dropout
    } else if row.click() {
        Check::Click
    } else {
        Check::Zipper
    };
    // the place to show: the largest residual, or for a dropout the quietest 20 ms
    let worst = if check == Check::Dropout {
        motion
            .iter()
            .flat_map(|r| r.clone().step_by(960).filter(|&n| n + 960 <= r.end))
            .min_by(|&a, &b| rms(&signal[a..a + 960]).total_cmp(&rms(&signal[b..b + 960])))
            .unwrap_or(0)
    } else {
        motion
            .iter()
            .flat_map(Clone::clone)
            .max_by(|&a, &b| left[a].abs().total_cmp(&left[b].abs()))
            .unwrap_or(0)
    };
    let reference = without(&recording.rests, &recording.onsets)
        .into_iter()
        .map(|r| rms(&signal[r]))
        .fold(1e-9, f64::max);
    let from = worst
        .saturating_sub(EXCERPT / 2)
        .min(signal.len().saturating_sub(EXCERPT));
    let part = from..(from + EXCERPT).min(signal.len());
    let slug = format!(
        "{}-{}-{}-{}",
        row.module.replace('/', "-"),
        index + 1,
        row.knob.split(' ').next().unwrap_or_default(),
        row.motion.replace(' ', "-")
    );
    let loud: Vec<f32> = left.iter().map(|v| v * 10.0).collect();
    let mut players = String::new();
    let takes = still
        .map(|still| ("still", "Knob held", still.as_slice()))
        .into_iter()
        .chain([
            ("moving", "Knob moving", signal.as_slice()),
            ("residual", "Residual +20 dB", loud.as_slice()),
        ]);
    for (name, label, samples) in takes {
        let file = out.join("wav").join(format!("{slug}-{name}.wav"));
        publish(&file, &wav(samples, 1)).map_err(|e| format!("{}: {e}", file.display()))?;
        player(&mut players, label, &[&samples[part.clone()]]);
    }
    let mut text = format!(
        "{}. {}, {}, {}{}. ",
        path,
        row.motion,
        row.device,
        row.stimulus,
        if row.struck {
            ", struck every 0.25 s"
        } else {
            ""
        }
    );
    let _ = write!(
        text,
        "Click {:.0} dB (rest {:.0}). Zipper {:.0} dB (rest {:.0}).",
        faults.click.moving_db,
        faults.click.rest_db,
        faults.zipper.moving_db,
        faults.zipper.rest_db
    );
    if let Some(dip) = faults.dip_db.filter(|_| row.dropout()) {
        let _ = write!(text, " Dropout {dip:.0} dB.");
    }
    Ok(section(
        &row.module,
        &format!("{}: {} at {}", check.name(), row.knob, row.motion),
        &text,
        &players,
        &picture::take(take, row.channel, &motion, reference, worst),
    ))
}

/// The finding of a reading that holds its sound.
pub(super) fn reading(reading: &Reading) -> Option<String> {
    let evidence = reading.evidence.as_ref()?;
    let channels: Vec<&[f32]> = evidence.channels.iter().map(Vec::as_slice).collect();
    let mut players = String::new();
    player(&mut players, "Output", &channels);
    Some(section(
        &reading.module,
        &format!("{}: {}", reading.check.name(), reading.value),
        &format!("{}. {}, {}.", reading.path, reading.device, reading.on),
        &players,
        &picture::sound(&evidence.channels, evidence.at),
    ))
}
