//! A take as a picture: the knob, the output, the difference to the still render and what is left of the output, on one time
//! axis, and a close-up of the worst place.

use std::{fmt::Write, ops::Range};

use super::run::Take;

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

/// The residual is drawn from -100 to +20 dB against `reference`, with the loudest resting residual as a dashed line.
pub(super) fn draw(take: &Take, motion: &[Range<usize>], reference: f64, worst: usize) -> String {
    let n = take.moving.len();
    let x = |sample: usize| LEFT as f64 + (sample as f64 / n as f64) * WIDTH as f64;
    let lanes = ["knob", "output", "minus still", "what is left"];
    let top = |lane: usize| 8 + lane * (LANE + GAP);
    let zoom_top = top(lanes.len()) + 20;
    let height = zoom_top + 2 * LANE + GAP + 24;
    let mut svg = Svg(format!(
        r#"<svg viewBox="0 0 {w} {height}" width="{w}" height="{height}" xmlns="http://www.w3.org/2000/svg" font-family="sans-serif" font-size="11">"#,
        w = LEFT + WIDTH + 8
    ));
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
    // knob position, from the values it took
    let (lo, hi) = take
        .values
        .iter()
        .fold((f64::MAX, f64::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    let knob: String = take
        .values
        .iter()
        .enumerate()
        .map(|(k, v)| {
            let y = top(0) as f64 + LANE as f64 * (1.0 - (v - lo) / (hi - lo).max(1e-9));
            format!("{:.1},{y:.1} ", x(k * 32))
        })
        .collect();
    svg.line(&knob, "#333");
    let scale = 1.0 / level_of(&take.moving).max(level_of(&take.still));
    let mid = |lane: usize| (top(lane) + LANE / 2) as f64;
    svg.envelope(&take.moving, scale, mid(1), "#2458a6");
    let delta: Vec<f32> = take
        .moving
        .iter()
        .zip(&take.still)
        .map(|(a, b)| a - b)
        .collect();
    svg.envelope(&delta, scale, mid(2), "#6a3d9a");
    let db_y = |amplitude: f64| {
        let db = (20.0 * (amplitude / reference).log10()).clamp(-100.0, TOP_DB);
        top(3) as f64 + (TOP_DB - db) / (TOP_DB + 100.0) * LANE as f64
    };
    let mut bars = String::new();
    for (column, chunk) in take.residual.chunks(n.div_ceil(WIDTH).max(1)).enumerate() {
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
    let rest = take
        .course
        .rest
        .iter()
        .flat_map(|r| {
            crate::measure::without(std::slice::from_ref(r), &take.onsets)
                .into_iter()
                .map(|r| level_of(&take.residual[r]))
        })
        .fold(1e-6, f64::max);
    let y = db_y(rest);
    let _ = write!(
        svg.0,
        r##"<path d="M{LEFT} {y:.1}h{WIDTH}" stroke="#000" stroke-dasharray="4 3"/>"##
    );
    // the onsets are not judged: washed out over the bars
    for onset in &take.onsets {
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
    for second in 0..=n / 48_000 {
        svg.text(
            x(second * 48_000) as usize,
            top(lanes.len()) + 2,
            &format!("{second} s"),
        );
    }
    // the close-up: 6 ms around the worst place
    let from = worst.saturating_sub(ZOOM / 2).min(n.saturating_sub(ZOOM));
    svg.text(
        4,
        zoom_top - 4,
        &format!(
            "close-up: 6 ms at {:.3} s (output above, what is left below, each at its own scale)",
            from as f64 / 48_000.0
        ),
    );
    for (row, signal) in [&take.moving, &take.residual].into_iter().enumerate() {
        let part = &signal[from..from + ZOOM];
        let top = zoom_top + row * (LANE + GAP);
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
        svg.line(&points, if row == 0 { "#2458a6" } else { "#b1361e" });
        // the block boundaries of the DSP
        for k in (from.div_ceil(32) * 32..from + ZOOM).step_by(32) {
            let x = LEFT as f64 + (k - from) as f64 * WIDTH as f64 / ZOOM as f64;
            let _ = write!(svg.0, r##"<path d="M{x:.1} {top}v4" stroke="#888"/>"##);
        }
        svg.text(4, top + LANE / 2, &format!("{peak:.4}"));
    }
    svg.0.push_str("</svg>");
    svg.0
}
