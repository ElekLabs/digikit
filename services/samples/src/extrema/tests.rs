use super::*;
use std::vec::Vec;

/// Frame `f` has `f + 1` in channel 0 and `-(f + 1)` in channel 1 (never 0, so zero shows only as the start of a column).
pub(crate) fn ramp(frames: u32, channels: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    for f in 0..frames {
        for c in 0..channels {
            let v = (f + 1) as i16;
            bytes.extend(if c == 0 { v } else { -v }.to_be_bytes());
        }
    }
    bytes
}

/// Fold `bytes` (the frames from `at`) into `out` in one go.
fn fold_window(
    out: &mut [[i16; 2]],
    first: u32,
    frames: u32,
    at: u32,
    bytes: &[u8],
    channels: usize,
) {
    if let Some(mut fold) = Fold::new(first, frames, out.len() as u32, at) {
        fold.feed(out, bytes, channels);
    }
}

/// The column of every frame by the rule, one frame at a time: what any source must give.
pub(crate) fn brute(frames: u32, columns: u32, channels: usize, pcm: &[u8]) -> Vec<[i16; 2]> {
    let mut out = std::vec![[0i16; 2]; columns as usize];
    for (rel, frame) in pcm.chunks_exact(2 * channels).enumerate() {
        let col = (rel as u64 * columns as u64 / frames as u64) as usize;
        for v in frame.chunks_exact(2) {
            widen(&mut out[col], i16::from_be_bytes([v[0], v[1]]));
        }
    }
    out
}

#[test]
fn a_column_holds_the_extrema_of_the_frames_of_its_part_and_zero() {
    for channels in 1..=2 {
        for columns in [1u32, 2, 3, 7, 10, 64] {
            for frames in [64u32, 100, 1000, 4000] {
                let pcm = ramp(frames, channels);
                for piece in [0u32, 1, 3, 100, 513] {
                    let mut out = std::vec![[0i16; 2]; columns as usize];
                    let mut at = 0u32;
                    let mut size = piece;
                    while at < frames {
                        let n = if size == 0 {
                            frames - at
                        } else {
                            size.min(frames - at)
                        };
                        let from = at as usize * 2 * channels;
                        fold_window(
                            &mut out,
                            12345,
                            frames,
                            12345 + at,
                            &pcm[from..from + n as usize * 2 * channels],
                            channels,
                        );
                        at += n;
                        if size > 1 {
                            size = size % 7 + 1;
                        }
                    }
                    // a window that starts at frame 12345 puts the same frames in the same columns
                    let mut shifted = std::vec![[0i16; 2]; columns as usize];
                    fold_window(&mut shifted, 0, frames, 0, &pcm, channels);
                    assert_eq!(
                        out,
                        brute(frames, columns, channels, &pcm),
                        "{channels} {columns} {frames} {piece}"
                    );
                    assert_eq!(shifted, out);
                }
            }
        }
    }
}

#[test]
fn more_columns_than_frames_leave_the_other_columns_at_zero() {
    let pcm = ramp(10, 1);
    let mut out = std::vec![[0i16; 2]; 64];
    fold_window(&mut out, 0, 10, 0, &pcm, 1);
    assert_eq!(out, brute(10, 64, 1, &pcm));
    assert_eq!(out.iter().filter(|p| **p != [0, 0]).count(), 10);
}

#[test]
fn frames_outside_the_window_are_ignored() {
    let pcm = ramp(8, 1);
    let mut out = [[0i16; 2]; 2];
    fold_window(&mut out, 10, 4, 9, &pcm[..2], 1);
    fold_window(&mut out, 10, 4, 14, &pcm[..2], 1);
    assert_eq!(out, [[0, 0], [0, 0]]);
    // a piece that runs past the end counts only the frames inside
    fold_window(&mut out, 10, 4, 12, &pcm, 1);
    assert_eq!(out, [[0, 0], [0, 2]]);
}

#[test]
fn columns_of_a_width_hold_the_frames_an_overview_puts_in_a_bin() {
    for channels in 1..=2 {
        for (frames, width) in [(10u32, 3u32), (1500, 3), (1000, 2), (7, 7), (8, 1)] {
            let pcm = ramp(frames, channels);
            let columns = frames.div_ceil(width) as usize;
            let mut out = std::vec![[0i16; 2]; columns];
            let mut at = 0u32;
            while at < frames {
                let n = 5.min(frames - at);
                let from = at as usize * 2 * channels;
                Fold::by_width(0, frames, width, at).unwrap().feed(
                    &mut out,
                    &pcm[from..from + n as usize * 2 * channels],
                    channels,
                );
                at += n;
            }
            let mut want = std::vec![[0i16; 2]; columns];
            for (f, frame) in pcm.chunks_exact(2 * channels).enumerate() {
                for v in frame.chunks_exact(2) {
                    widen(
                        &mut want[f / width as usize],
                        i16::from_be_bytes([v[0], v[1]]),
                    );
                }
            }
            assert_eq!(out, want, "{channels} {frames} {width}");
        }
    }
}
