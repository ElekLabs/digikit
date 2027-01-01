use super::*;

#[test]
fn a_read_covers_whole_chunks_from_the_sector_of_its_first_one() {
    let read = |channels, frames, c| {
        let r = read_of(channels, frames, c);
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
            let mut c = 0;
            while c < u32::div_ceil(frames, PAGE_FRAMES) {
                let r = read_of(channels, frames, c);
                assert_eq!(
                    r.sector as usize,
                    chunk_bytes(channels) * c as usize / SECTOR
                );
                assert!(r.sectors as usize <= READ_SECTORS && r.chunks > 0);
                c += r.chunks;
                let end = 64 + (frames.min(c * PAGE_FRAMES) * 2 * channels) as usize;
                assert!(r.sector as usize * SECTOR + r.sectors as usize * SECTOR >= end);
            }
            assert_eq!(c, u32::div_ceil(frames, PAGE_FRAMES));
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
