//! When a sound has ended.

use super::level::{db, rms};

/// 10 ms.
const WINDOW: usize = 480;

/// The sample from which every 10 ms window stays under `floor_dbfs`; `None` when the signal ends above it.
pub fn tail_end(x: &[f32], floor_dbfs: f64) -> Option<usize> {
    let windows: Vec<&[f32]> = x.chunks(WINDOW).collect();
    let loud = windows.iter().rposition(|w| db(rms(w)) >= floor_dbfs);
    match loud {
        None => Some(0),
        Some(i) if i + 1 < windows.len() => Some((i + 1) * WINDOW),
        Some(_) => None,
    }
}
