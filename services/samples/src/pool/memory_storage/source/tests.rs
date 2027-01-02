use super::*;
use crate::pool::memory_storage::fakes;
use std::boxed::Box;
use std::collections::BTreeMap;
use std::vec::Vec;

fn planes(frames: u32, channels: u32) -> Planes {
    Planes { frames, channels }
}

/// The source of a file of `frames` frames on the card, and its overview.
fn source(frames: u32, channels: u32) -> SampleSource {
    fakes::put("a", fakes::file(1, frames, channels));
    let file = fakes::reader().lease(c"a").unwrap().file();
    let overview = Box::leak(Box::new(Overview::new()));
    // SAFETY: the overview is this source's
    unsafe { SampleSource::new(file, planes(frames, channels), overview) }
}

/// Every page of `s`, in the order it gives them.
fn pages(s: &mut SampleSource) -> Vec<(u32, Box<[u8; PAGE_BYTES]>)> {
    let mut scratch = Box::new(Scratch([0; SCRATCH_BYTES]));
    let mut out = Vec::new();
    let mut page = Box::new([0; PAGE_BYTES]);
    while let Some(index) = s.next_page(&mut scratch, &mut page).unwrap() {
        out.push((index, page.clone()));
    }
    out
}

#[test]
fn each_plane_arrives_in_its_own_pages() {
    for (frames, channels) in [
        (3000, 2),
        (5000, 1),
        (4096, 2),
        (1, 1),
        (20 * PAGE_FRAMES, 2),
    ] {
        let got: BTreeMap<_, _> = pages(&mut source(frames, channels)).into_iter().collect();
        let of_plane = planes(frames, channels).pages();
        assert_eq!(got.len() as u32, channels * of_plane);
        for c in 0..channels {
            for i in 0..frames {
                let page = &got[&(c * of_plane + i / PAGE_FRAMES)];
                let at = (i % PAGE_FRAMES) as usize * 2;
                assert_eq!(
                    i16::from_be_bytes([page[at], page[at + 1]]),
                    fakes::sample(1, i, c),
                    "{frames}/{channels} plane {c} frame {i}"
                );
            }
        }
    }
}

#[test]
fn pages_go_left_then_right_chunk_by_chunk() {
    let order: Vec<u32> = pages(&mut source(3000, 2)).iter().map(|p| p.0).collect();
    assert_eq!(order, [0, 2, 1, 3]);
}

#[test]
fn a_failed_card_read_ends_the_source() {
    // 15 mono chunks a read: the second read fails
    let mut s = source(20 * PAGE_FRAMES, 1);
    fakes::fail_read(fakes::reads() + 2);
    let mut scratch = Box::new(Scratch([0; SCRATCH_BYTES]));
    let mut page = [0; PAGE_BYTES];
    for c in 0..15 {
        assert_eq!(s.next_page(&mut scratch, &mut page), Ok(Some(c)));
    }
    assert_eq!(s.next_page(&mut scratch, &mut page), Err(ReadFailed));
}

#[test]
fn a_read_covers_whole_chunks_from_the_sector_of_its_first_one() {
    let read = |channels, frames, c| {
        let r = read_of(planes(frames, channels), c);
        (r.sector, r.sectors, r.chunks)
    };
    // stereo 5000 frames: three chunks of 8 KiB, the last one 904 frames; the PCM starts at byte 64
    assert_eq!(read(2, 5000, 0), (0, 40, 3));
    assert_eq!(read(2, 5000, 2), (32, 8, 1));
    assert_eq!(read(1, 5000, 1), (8, 12, 2));
    assert_eq!(read(1, 2048, 0), (0, 9, 1));
}

#[test]
fn reads_taken_one_after_the_other_cover_every_chunk_once_inside_the_buffer() {
    for channels in [1, 2] {
        for frames in [1, 2047, 2048, 2049, 30_000, 140_000, 300_000] {
            let p = planes(frames, channels);
            let mut c = 0;
            while c < p.pages() {
                let r = read_of(p, c);
                assert_eq!(
                    r.sector as usize,
                    chunk_bytes(channels) * c as usize / SECTOR
                );
                assert!(r.sectors as usize * SECTOR <= SCRATCH_BYTES && r.chunks > 0);
                c += r.chunks;
                let end = 64 + (frames.min(c * PAGE_FRAMES) * 2 * channels) as usize;
                assert!(r.sector as usize * SECTOR + r.sectors as usize * SECTOR >= end);
            }
            assert_eq!(c, p.pages());
        }
    }
}

#[test]
fn a_page_holds_one_plane_and_zero_after_it() {
    let pcm = [1, 2, 3, 4, 5, 6, 7, 8];
    let mut page = [0xffu8; PAGE_BYTES];
    fill_page(&mut page, &pcm, 2, 1);
    assert_eq!(page[..6], [3, 4, 7, 8, 0, 0]);
    assert!(page[4..].iter().all(|&b| b == 0));
    fill_page(&mut page, &pcm, 1, 0);
    assert_eq!(page[..10], [1, 2, 3, 4, 5, 6, 7, 8, 0, 0]);
}
