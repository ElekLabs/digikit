//! Where the pages of a sample are in its file, and the page data. Chunk `c` of a sample is `PAGE_FRAMES` frames: one mono page, or one page
//! of each stereo plane. The PCM (big-endian, interleaved for stereo) starts at byte 64 of the file.
use super::allocator::{PAGE_BYTES, PAGE_FRAMES};
use dkrt_sdk::sample::HEADER_BYTES;

pub const SECTOR: usize = 512;
/// One card read: 64 KiB, the most the store reads at once (15 mono or 7 stereo chunks).
pub const READ_SECTORS: usize = 128;

/// One card read that covers whole chunks from chunk `c` on. Chunk `c + j` starts at byte `HEADER_BYTES + j * chunk_bytes` of the buffer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Read {
    pub sector: u32,
    pub sectors: u32,
    pub chunks: u32,
}

/// Bytes of PCM of one chunk.
pub fn chunk_bytes(channels: u32) -> usize {
    PAGE_BYTES * channels as usize
}

/// Frames of chunk `c`: `PAGE_FRAMES`, less in the last one.
pub fn chunk_frames(frames: u32, c: u32) -> u32 {
    (frames - c * PAGE_FRAMES).min(PAGE_FRAMES)
}

/// The read that starts with chunk `c` (`c < frames.div_ceil(PAGE_FRAMES)`).
pub fn read_of(channels: u32, frames: u32, c: u32) -> Read {
    let bytes = chunk_bytes(channels);
    let most = (READ_SECTORS * SECTOR - HEADER_BYTES) / bytes;
    let chunks = (frames.div_ceil(PAGE_FRAMES) - c).min(most as u32);
    let last = chunk_frames(frames, c + chunks - 1);
    let end = HEADER_BYTES + (chunks as usize - 1) * bytes + (last * 2 * channels) as usize;
    Read {
        sector: ((HEADER_BYTES + bytes * c as usize) / SECTOR) as u32,
        sectors: end.div_ceil(SECTOR) as u32,
        chunks,
    }
}

/// The page of plane `plane` of a chunk's `pcm` (its halves stay as they are); the rest of the page is zero.
pub fn fill_page(page: &mut [u8; PAGE_BYTES], pcm: &[u8], channels: u32, plane: u32) {
    let stride = 2 * channels as usize;
    let half = 2 * plane as usize;
    let mut n = 0;
    for (to, frame) in page
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip(pcm.chunks_exact(stride))
    {
        to.copy_from_slice(&frame[half..half + 2]);
        n += 2;
    }
    page[n..].fill(0);
}

#[cfg(test)]
mod tests;
