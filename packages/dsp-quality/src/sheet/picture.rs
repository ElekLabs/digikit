//! Pictures: a take (knob, output, difference to the still render and residual on one time axis) and a plain sound, each with a
//! close-up of the place to look at.

use std::{fmt::Write, ops::Range};

use crate::{measure::without, motion::Take};

const WIDTH: usize = 1000;
const LEFT: usize = 90;
const LANE: usize = 90;
const GAP: usize = 14;
const ZOOM: usize = 288;
/// A click can stand above the RMS of the signal it sits in.
const TOP_DB: f64 = 20.0;

struct Svg(String);

impl Svg {
    fn rect(&mut self, x: f64, y: usize, width: f64, height: usize, fill: &str) {
        let _ = write!(
            self.0,
            r#"<rect x="{x:.1}" y="{y}" width="{width:.1}" height="{height}" fill="{fill}"/>"#
        );
    }

    fn text(&mut self, x: usize, y: usize, text: &str) {
        let _ = write!(self.0, r#"<text x="{x}" y="{y}">{text}</text>"#);
    }

    fn line(&mut self, points: &str, stroke: &str) {
        let _ = write!(
            self.0,
            r#"<polyline points="{points}" fill="none" stroke="{stroke}" stroke-width="1"/>"#
        );
    }

    /// One vertical stroke for each pixel column, from the lowest to the highest sample in it.
    fn envelope(&mut self, x: &[f32], scale: f64, mid: f64, stroke: &str) {
        let mut path = String::new();
        for (column, chunk) in x.chunks(x.len().div_ceil(WIDTH).max(1)).enumerate() {
            let (lo, hi) = chunk
                .iter()
                .fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
            let y = |v: f32| mid - (f64::from(v) * scale).clamp(-1.0, 1.0) * (LANE as f64 / 2.0);
            let _ = write!(path, "M{} {:.1}V{:.1}", LEFT + column, y(hi), y(lo) + 0.6);
        }
        let _ = write!(
            self.0,
            r#"<path d="{path}" stroke="{stroke}" fill="none"/>"#
        );
    }
}

fn level_of(x: &[f32]) -> f64 {
    x.iter()
        .fold(0.0_f64, |top, &v| top.max(f64::from(v).abs()))
        .max(1e-6)
}

/// 6 ms around `at`, sample by sample, with the block boundaries of the DSP.
fn close_up(svg: &mut Svg, top: usize, signals: &[(&[f32], &str)], at: usize) {
    let n = signals.first().map_or(0, |(s, _)| s.len());
    let from = at.saturating_sub(ZOOM / 2).min(n.saturating_sub(ZOOM));
    svg.text(
        4,
        top - 4,
        &format!("6 ms at {:.3} s", from as f64 / 48_000.0),
    );
    for (row, (signal, colour)) in signals.iter().enumerate() {
        let part = &signal[from..(from + ZOOM).min(n)];
        let top = top + row * (LANE + GAP);
        svg.rect(LEFT as f64, top, WIDTH as f64, LANE, "#f4f4f4");
        let peak = level_of(part);
        let points: String = part
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                format!(
                    "{:.1},{:.1} ",
                    LEFT as f64 + i as f64 * WIDTH as f64 / ZOOM as f64,
                    top as f64 + LANE as f64 / 2.0 * (1.0 - f64::from(v) / peak)
                )
            })
            .collect();
        svg.line(&points, colour);
        for k in (from.div_ceil(32) * 32..from + ZOOM).step_by(32) {
            let x = LEFT as f64 + (k - from) as f64 * WIDTH as f64 / ZOOM as f64;
            let _ = write!(svg.0, r##"<path d="M{x:.1} {top}v4" stroke="#888"/>"##);
        }
        svg.text(4, top + LANE / 2, &format!("{peak:.4}"));
    }
}

fn open(height: usize) -> Svg {
    Svg(format!(
        r#"<svg viewBox="0 0 {w} {height}" width="{w}" height="{height}" xmlns="http://www.w3.org/2000/svg" font-family="sans-serif" font-size="11">"#,
        w = LEFT + WIDTH + 8
    ))
}

fn seconds(svg: &mut Svg, n: usize, y: usize) {
    for second in 0..=n / 48_000 {
        let x = LEFT + second * 48_000 * WIDTH / n.max(1);
        svg.text(x, y, &format!("{second} s"));
    }
}

/// The output of each channel, a line at the place to look at, and the close-up of it.
pub(super) fn sound(channels: &[Vec<f32>], at: usize) -> String {
    let n = channels.first().map_or(0, Vec::len);
    let top = |lane: usize| 8 + lane * (LANE + GAP);
    let zoom_top = top(channels.len()) + 20;
    let mut svg = open(zoom_top + channels.len() * (LANE + GAP) + 8);
    let scale = 1.0 / channels.iter().map(|c| level_of(c)).fold(1e-6, f64::max);
    for (lane, (signal, name)) in channels.iter().zip(["left", "right"]).enumerate() {
        svg.rect(LEFT as f64, top(lane), WIDTH as f64, LANE, "#f4f4f4");
        svg.text(
            4,
            top(lane) + LANE / 2,
            if channels.len() == 1 { "output" } else { name },
        );
        svg.envelope(signal, scale, (top(lane) + LANE / 2) as f64, "#2458a6");
    }
    let x = LEFT as f64 + at as f64 / n.max(1) as f64 * WIDTH as f64;
    let _ = write!(
        svg.0,
        r##"<path d="M{x:.1} 8v{}" stroke="#b1361e"/>"##,
        top(channels.len()) - GAP - 8
    );
    seconds(&mut svg, n, top(channels.len()) + 2);
    let close: Vec<(&[f32], &str)> = channels.iter().map(|c| (c.as_slice(), "#2458a6")).collect();
    close_up(&mut svg, zoom_top, &close, at);
    svg.0.push_str("</svg>");
    svg.0
}

/// The residual is drawn from -100 to +20 dB against `reference`, with the loudest resting residual as a dashed line.
pub(super) fn take(
    take: &Take,
    channel: usize,
    motion: &[Range<usize>],
    reference: f64,
    worst: usize,
) -> String {
    let recording = &take.recording;
    let moving = &recording.channels[channel];
    // a capture of another target may have no still take
    let still = take.still.get(channel).unwrap_or(moving);
    let residual = &take.residuals[channel];
    let n = moving.len();
    let x = |sample: usize| LEFT as f64 + (sample as f64 / n as f64) * WIDTH as f64;
    let minus = if take.still.is_empty() {
        ""
    } else {
        "minus held"
    };
    let lanes = ["knob", "output", minus, "residual"];
    let top = |lane: usize| 8 + lane * (LANE + GAP);
    let zoom_top = top(lanes.len()) + 20;
    let mut svg = open(zoom_top + 2 * LANE + GAP + 8);
    for (lane, name) in lanes.iter().enumerate() {
        svg.rect(LEFT as f64, top(lane), WIDTH as f64, LANE, "#f4f4f4");
        for range in motion {
            svg.rect(
                x(range.start),
                top(lane),
                x(range.end) - x(range.start),
                LANE,
                "#fdeac2",
            );
        }
        svg.text(4, top(lane) + LANE / 2, name);
    }
    // the knob as set, and the word the DSP gets in grey
    let line = |values: &[f64]| -> String {
        let (lo, hi) = values
            .iter()
            .fold((f64::MAX, f64::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
        values
            .iter()
            .enumerate()
            .map(|(k, v)| {
                let y = top(0) as f64 + LANE as f64 * (1.0 - (v - lo) / (hi - lo).max(1e-9));
                format!("{:.1},{y:.1} ", x(k * 32))
            })
            .collect()
    };
    svg.line(&line(&take.values), "#999");
    svg.line(&line(&recording.positions), "#222");
    let scale = 1.0 / level_of(moving).max(level_of(still));
    let mid = |lane: usize| (top(lane) + LANE / 2) as f64;
    svg.envelope(moving, scale, mid(1), "#2458a6");
    let delta: Vec<f32> = moving.iter().zip(still).map(|(a, b)| a - b).collect();
    svg.envelope(&delta, scale, mid(2), "#6a3d9a");
    let db_y = |amplitude: f64| {
        let db = (20.0 * (amplitude / reference).log10()).clamp(-100.0, TOP_DB);
        top(3) as f64 + (TOP_DB - db) / (TOP_DB + 100.0) * LANE as f64
    };
    let mut bars = String::new();
    for (column, chunk) in residual.chunks(n.div_ceil(WIDTH).max(1)).enumerate() {
        let _ = write!(
            bars,
            "M{} {}V{:.1}",
            LEFT + column,
            top(3) + LANE,
            db_y(level_of(chunk))
        );
    }
    let _ = write!(
        svg.0,
        r##"<path d="{bars}" stroke="#b1361e" fill="none"/>"##
    );
    let rest = without(&recording.rests, &recording.onsets)
        .into_iter()
        .map(|r| level_of(&residual[r]))
        .fold(1e-6, f64::max);
    let y = db_y(rest);
    let _ = write!(
        svg.0,
        r##"<path d="M{LEFT} {y:.1}h{WIDTH}" stroke="#000" stroke-dasharray="4 3"/>"##
    );
    // the onsets are not judged: washed out over the bars
    for onset in &recording.onsets {
        let end = onset.end.min(n);
        if onset.start < end {
            svg.rect(
                x(onset.start),
                top(3),
                x(end) - x(onset.start),
                LANE,
                "#ffffffb0",
            );
        }
    }
    for db in [TOP_DB, 0.0, -50.0, -100.0] {
        let at = db_y(reference * 10_f64.powf(db / 20.0));
        svg.text(58, at as usize + 4, &format!("{db:.0}"));
    }
    seconds(&mut svg, n, top(lanes.len()) + 2);
    close_up(
        &mut svg,
        zoom_top,
        &[(moving, "#2458a6"), (residual, "#b1361e")],
        worst,
    );
    svg.0.push_str("</svg>");
    svg.0
}
