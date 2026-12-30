//! The step that reads a peak window from the card file: the columns it gives against the rule, the sectors it reads, and what it does with a file that is not the entry's.
use super::*;
use crate::extrema::tests::brute;
use crate::pool::store_pool::overview::Overview;
use crate::pool::store_pool::tests::{add_file, native, rig, Rig, HOST};
use crate::pool::window_source::WindowSource;
use dkrt_sdk::sample_tracks::Handle;
use dkrt_sdk::E_READ;
use std::vec::Vec;

fn handle(frames: u32, channels: u32) -> Handle {
    Handle {
        id: 0,
        token: 1,
        base_l: 0,
        base_r: 0,
        frames,
        rate: 48000,
        channels,
    }
}

fn cut(first: u32, frames: u32, columns: u32) -> Cut {
    Cut {
        first,
        frames,
        columns,
        width: 0,
        stamp: 0,
    }
}

/// The PCM of frames `[first, first + frames)` of the file `native(total, channels)` has.
fn pcm(total: u32, channels: u32, first: u32, frames: u32) -> Vec<u8> {
    let stride = 2 * channels as usize;
    let at = 64 + first as usize * stride;
    native(total, channels)[at..at + frames as usize * stride].to_vec()
}

/// Windows over files, the way a backing's source reads them: `(file frames, channels, first, window frames, columns)`. The file is long enough for three steps at the end.
const CASES: &[(u32, u32, u32, u32, u32)] = &[
    (1000, 1, 0, 1000, 95),
    (1000, 2, 0, 1000, 95),
    (1000, 2, 250, 333, 64),
    (50, 1, 0, 50, 128),
    (7, 2, 0, 7, 3),
    (40000, 1, 0, 40000, 95),
    (40000, 2, 0, 40000, 95),
    (40000, 2, 8000, 8000, 95),
    (40000, 2, 39000, 1000, 95),
    (40000, 1, 17, 30001, 1),
    (3000, 2, 1500, 1, 1),
];

/// The columns a source gives by calling its step until it is done. `Adapter` is a step of the adapter's kind that folds one frame at a time by the rule alone.
fn run(
    source: &WindowSource,
    file: &Rig,
    total: u32,
    channels: u32,
    first: u32,
    frames: u32,
    columns: u32,
) -> Result<Vec<[i16; 2]>, i32> {
    let _ = file;
    let mut out = std::vec![[0i16; 2]; columns as usize];
    let mut cursor = first;
    let mut run = Run::zeroed();
    let path = b"a.nat\0";
    for _ in 0..64 {
        let rc = unsafe {
            source.step(
                &handle(total, channels),
                path.as_ptr(),
                cut(first, frames, columns),
                out.as_mut_ptr().cast(),
                &mut cursor,
                &mut run,
            )
        };
        match rc {
            1 => continue,
            dkrt_sdk::E_BUSY => continue,
            0 => {
                assert_eq!(cursor, first + frames);
                return Ok(out);
            }
            e => return Err(e),
        }
    }
    panic!("the window did not end");
}

std::thread_local! {
    /// What the test adapter reads: the file as the adapter's own record would have it.
    static ADAPTER_FILE: core::cell::RefCell<(Vec<u8>, u32)> = const { core::cell::RefCell::new((Vec::new(), 1)) };
}

/// A step of the adapter's kind (`dkpool_window_step`): it reads at most 4096 frames from the cursor and folds each by `(frame - first) * columns / frames`.
unsafe extern "C" fn adapter_step(
    _: *const Handle,
    _: *const u8,
    first: u32,
    frames: u32,
    columns: u32,
    out: *mut i16,
    cursor: *mut u32,
) -> i32 {
    let (file, channels) = ADAPTER_FILE.with(|f| f.borrow().clone());
    let stride = 2 * channels as usize;
    let at = *cursor;
    let end = (first + frames).min(at + 4096);
    for f in at..end {
        let col = ((f - first) as u64 * columns as u64 / frames as u64) as usize;
        for c in 0..channels as usize {
            let i = 64 + f as usize * stride + 2 * c;
            let v = i16::from_be_bytes([file[i], file[i + 1]]);
            *out.add(2 * col) = (*out.add(2 * col)).min(v);
            *out.add(2 * col + 1) = (*out.add(2 * col + 1)).max(v);
        }
    }
    *cursor = end;
    i32::from(end < first + frames)
}

#[test]
fn the_card_file_and_the_adapter_give_the_same_columns_for_the_same_file() {
    for &(total, channels, first, frames, columns) in CASES {
        let r = rig(224, 0);
        add_file("a.nat", total, channels);
        ADAPTER_FILE.with(|f| *f.borrow_mut() = (native(total, channels), channels));
        let want = brute(
            frames,
            columns,
            channels as usize,
            &pcm(total, channels, first, frames),
        );
        let file = run(
            &WindowSource::File(r.pool.reader),
            &r,
            total,
            channels,
            first,
            frames,
            columns,
        )
        .unwrap();
        let adapter = run(
            &WindowSource::Adapter(adapter_step),
            &r,
            total,
            channels,
            first,
            frames,
            columns,
        )
        .unwrap();
        assert_eq!(
            file, want,
            "file {total} {channels} {first} {frames} {columns}"
        );
        assert_eq!(
            adapter, file,
            "adapter {total} {channels} {first} {frames} {columns}"
        );
    }
}

#[test]
fn a_step_reads_a_bounded_run_of_the_frames_of_the_window_only() {
    let r = rig(224, 0);
    // 80 s of stereo, a window of a fifth of it from the middle
    let total = 80 * 48000;
    let (first, frames) = (total / 2, total / 5);
    add_file("a.nat", total, 2);
    let mut out = std::vec![[0i16; 2]; 95];
    let mut cursor = first;
    HOST.with(|h| h.borrow_mut().reads.clear());
    let more = step(
        &r.pool.reader,
        c"a.nat",
        total,
        cut(first, frames, 95),
        &mut out,
        &mut cursor,
        &mut Run::zeroed(),
    )
    .unwrap();
    assert!(more);
    assert_eq!(
        cursor - first,
        (STEP_BYTES / 4) as u32,
        "a step counts at most STEP_BYTES of PCM"
    );
    let reads = HOST.with(|h| h.borrow().reads.clone());
    let sectors: u32 = reads.iter().map(|r| r.1).sum();
    // the header sector, then the sectors of the step (one more when the first frame is not at a sector's start)
    assert!(
        sectors as usize <= 2 + STEP_BYTES / 512 && sectors as usize > STEP_BYTES / 512,
        "{sectors}"
    );
    assert!(
        reads.len() <= 1 + (STEP_BYTES / 512).div_ceil(RUN_SECTORS) + 1,
        "{} reads",
        reads.len()
    );
    assert_eq!(reads[0], (0, 1));
    let from = (64 + first * 4) / 512;
    assert!(reads[1..].iter().all(|&(s, _)| s >= from), "{reads:?}");
    assert!(
        reads[1..].iter().all(|&(_, n)| n as usize <= RUN_SECTORS),
        "a run holds at most RUN_SECTORS sectors"
    );
    assert!(
        reads[1..]
            .iter()
            .filter(|r| r.1 as usize == RUN_SECTORS)
            .count()
            >= 1,
        "the PCM is read in runs"
    );
}

/// A run reads only sectors of the file's own extent (the fake refuses a read past the file's last sector, as the store does with `E_RANGE`), whatever the run's size, the file's
/// length, the window's start or its end: files that end just before, on and after a sector edge, windows that start at every offset of a sector and end at the file's last frame.
#[test]
fn runs_stay_inside_the_extent_for_any_start_and_any_file_end() {
    let source_for = |r: &Rig| WindowSource::File(r.pool.reader);
    for channels in [1u32, 2] {
        // a frame is 2 or 4 bytes and the header 64: these lengths put the last frame at every offset of a sector and the end of the PCM on both sides of a sector edge
        for total in (1u32..=140).chain([
            255, 256, 257, 1000, 1023, 1024, 1025, 4095, 4096, 4097, 9000,
        ]) {
            let r = rig(224, 0);
            add_file("a.nat", total, channels);
            let source = source_for(&r);
            for (first, frames, columns) in [
                (0, total, 1),
                (0, total, 95),
                (total / 2, total - total / 2, 7),
                (total.saturating_sub(1), 1, 1),
                (total / 3, (total / 3).max(1).min(total - total / 3), 3),
            ] {
                if frames == 0 || first + frames > total {
                    continue;
                }
                let got = run(&source, &r, total, channels, first, frames, columns)
                    .unwrap_or_else(|e| panic!("{channels} channels {total} frames, window {first}+{frames}: error {e}"));
                assert_eq!(
                    got,
                    brute(
                        frames,
                        columns,
                        channels as usize,
                        &pcm(total, channels, first, frames)
                    ),
                    "{channels} channels {total} frames, window {first}+{frames} in {columns}"
                );
            }
        }
    }
    // the runs of the longest window take every size from 1 to RUN_SECTORS: the reads end exactly at the PCM's last sector
    let r = rig(224, 0);
    let total = 40000;
    add_file("a.nat", total, 2);
    HOST.with(|h| h.borrow_mut().reads.clear());
    run(
        &WindowSource::File(r.pool.reader),
        &r,
        total,
        2,
        0,
        total,
        95,
    )
    .unwrap();
    let last = HOST.with(|h| h.borrow().reads.iter().map(|&(s, n)| s + n).max().unwrap());
    assert_eq!(
        last as usize,
        (64 + total as usize * 4).div_ceil(512),
        "no read past the PCM's last sector"
    );
}

#[test]
fn a_read_error_ends_the_window_and_a_repeat_gives_the_same_columns() {
    let r = rig(224, 0);
    add_file("a.nat", 40000, 2);
    let source = WindowSource::File(r.pool.reader);
    // the file ends being readable in the middle of the window
    HOST.with(|h| h.borrow_mut().fail_from_sector = Some(200));
    assert_eq!(run(&source, &r, 40000, 2, 0, 40000, 95), Err(E_READ));
    HOST.with(|h| h.borrow_mut().fail_from_sector = None);
    let again = run(&source, &r, 40000, 2, 0, 40000, 95).unwrap();
    assert_eq!(again, brute(40000, 95, 2, &pcm(40000, 2, 0, 40000)));
}

#[test]
fn a_file_that_is_not_the_entrys_is_never_counted() {
    let r = rig(224, 0);
    add_file("a.nat", 1000, 2);
    let source = WindowSource::File(r.pool.reader);
    // the entry was loaded from a file of another length: the path now names another file
    assert_eq!(run(&source, &r, 999, 2, 0, 999, 10), Err(E_CHANGED));
    // the path names no file
    let mut out = [[0i16; 2]; 4];
    let mut cursor = 0;
    assert_eq!(
        step(
            &r.pool.reader,
            c"gone.nat",
            1000,
            cut(0, 1000, 4),
            &mut out,
            &mut cursor,
            &mut Run::zeroed()
        ),
        Err(E_CHANGED)
    );
    assert_eq!((cursor, out), (0, [[0; 2]; 4]), "nothing was counted");
}

#[test]
fn arguments_outside_the_entry_are_refused() {
    let r = rig(224, 0);
    add_file("a.nat", 1000, 1);
    let mut out = [[0i16; 2]; 4];
    let reader = &r.pool.reader;
    let go = |first, frames, cursor0, out: &mut [[i16; 2]]| {
        let mut cursor = cursor0;
        step(
            reader,
            c"a.nat",
            1000,
            cut(first, frames, out.len() as u32),
            out,
            &mut cursor,
            &mut Run::zeroed(),
        )
    };
    assert_eq!(go(900, 101, 900, &mut out), Err(E_RANGE));
    assert_eq!(go(0, 0, 0, &mut out), Err(E_CONTRACT));
    assert_eq!(go(100, 100, 99, &mut out), Err(E_CONTRACT));
    assert_eq!(go(100, 100, 201, &mut out), Err(E_CONTRACT));
    assert_eq!(go(0, 10, 0, &mut []), Err(E_CONTRACT));
}

#[test]
fn a_file_with_another_content_hash_is_never_counted() {
    let r = rig(224, 0);
    add_file("a.nat", 1000, 2);
    HOST.with(|h| h.borrow_mut().hash = 0x1234_5678);
    let mut out = [[0i16; 2]; 4];
    let mut go = |stamp| {
        let mut cursor = 0;
        step(
            &r.pool.reader,
            c"a.nat",
            1000,
            Cut {
                stamp,
                ..cut(0, 1000, 4)
            },
            &mut out,
            &mut cursor,
            &mut Run::zeroed(),
        )
    };
    // a file of the same length that replaced the entry's file
    assert_eq!(go(0x1234_5679), Err(E_CHANGED));
    assert!(go(0x1234_5678).is_ok());
}

#[test]
fn columns_of_a_width_are_the_bins_of_an_overview() {
    for (total, channels) in [(1000u32, 1u32), (40000, 2), (7, 2)] {
        let r = rig(224, 0);
        add_file("a.nat", total, channels);
        let width = total.div_ceil(512);
        let columns = total.div_ceil(width);
        let mut out = std::vec![[0i16; 2]; columns as usize];
        let (mut cursor, mut run) = (0, Run::zeroed());
        let cut = Cut {
            width,
            ..cut(0, total, columns)
        };
        while step(
            &r.pool.reader,
            c"a.nat",
            total,
            cut,
            &mut out,
            &mut cursor,
            &mut run,
        )
        .unwrap()
        {}
        let mut want = Overview::new();
        want.begin(0, 0, 1, total);
        want.feed(
            0,
            &native(total, channels)[64..64 + total as usize * 2 * channels as usize]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| i16::from_be_bytes(*b))
                .collect::<Vec<_>>(),
            channels as usize,
        );
        want.finish();
        assert_eq!(&out[..], want.bins(0, 0, 1).unwrap(), "{total} {channels}");
    }
}

#[test]
fn a_busy_store_is_tried_again_by_the_next_step_and_gives_the_same_columns() {
    let r = rig(224, 0);
    add_file("a.nat", 40000, 2);
    let source = WindowSource::File(r.pool.reader);
    // the lease works, three reads of the step find the store taken: each of those steps ends with "again", counting nothing
    HOST.with(|h| h.borrow_mut().busy_reads = 3);
    let busy = run(&source, &r, 40000, 2, 0, 40000, 95).unwrap();
    assert_eq!(busy, brute(40000, 95, 2, &pcm(40000, 2, 0, 40000)));
}
