//! `SampleSource`: the bytes of one load, page by page, on the worker task. The sample's file is read in ranges, each chunk of
//! `PAGE_FRAMES` frames becomes one page (mono) or two (stereo, left then right), and the overview is folded on the way. The PCM
//! (big-endian, interleaved for stereo) starts at byte 64 of the file.
use super::overview::Overview;
use super::planes::{Planes, PAGE_FRAMES};
use dkrt_abi::store_reader::FileRef;
use dkrt_sdk::sample::HEADER_BYTES;
use dkrt_sound_memory::{ReadFailed, Scratch, Source, PAGE_BYTES, SCRATCH_BYTES};

pub const SECTOR: usize = 512;

/// One card read that covers whole chunks from chunk `c` on. Chunk `c + j` starts at byte `HEADER_BYTES + j * chunk_bytes` of the buffer.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
struct Read {
    first: u32,
    chunks: u32,
    sector: u32,
    sectors: u32,
}

/// Bytes of PCM of one chunk.
fn chunk_bytes(channels: u32) -> usize {
    PAGE_BYTES * channels as usize
}

/// Frames of chunk `c`: `PAGE_FRAMES`, less in the last one.
fn chunk_frames(frames: u32, c: u32) -> u32 {
    (frames - c * PAGE_FRAMES).min(PAGE_FRAMES)
}

/// The read that starts with chunk `c` (`c < frames.div_ceil(PAGE_FRAMES)`): at most the scratch buffer (15 mono or 7 stereo chunks).
fn read_of(planes: Planes, c: u32) -> Read {
    let bytes = chunk_bytes(planes.channels);
    let most = (SCRATCH_BYTES - HEADER_BYTES) / bytes;
    let chunks = (planes.pages() - c).min(most as u32);
    let last = chunk_frames(planes.frames, c + chunks - 1);
    let end = HEADER_BYTES + (chunks as usize - 1) * bytes + (last * 2 * planes.channels) as usize;
    Read {
        first: c,
        chunks,
        sector: ((HEADER_BYTES + bytes * c as usize) / SECTOR) as u32,
        sectors: end.div_ceil(SECTOR) as u32,
    }
}

/// The page of plane `plane` of a chunk's `pcm` (its halves stay as they are); the rest of the page is zero.
fn fill_page(page: &mut [u8; PAGE_BYTES], pcm: &[u8], channels: u32, plane: u32) {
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

#[derive(Clone, Copy)]
pub struct SampleSource {
    file: FileRef,
    planes: Planes,
    overview: *mut Overview,
    /// Pages given out.
    out: u32,
    /// What the scratch buffer holds.
    read: Read,
}

impl SampleSource {
    /// # Safety
    /// `overview` is valid, and this source alone writes it, until the fill of the source has ended.
    pub(crate) unsafe fn new(file: FileRef, planes: Planes, overview: *mut Overview) -> Self {
        SampleSource {
            file,
            planes,
            overview,
            out: 0,
            read: Read::default(),
        }
    }
}

impl Source for SampleSource {
    fn next_page(
        &mut self,
        scratch: &mut Scratch,
        page: &mut [u8; PAGE_BYTES],
    ) -> Result<Option<u32>, ReadFailed> {
        let Planes { frames, channels } = self.planes;
        let (c, plane) = (self.out / channels, self.out % channels);
        if c >= self.planes.pages() {
            return Ok(None);
        }
        if c >= self.read.first + self.read.chunks {
            let read = read_of(self.planes, c);
            let len = read.sectors as usize * SECTOR;
            self.file
                .read_into(read.sector, &mut scratch.0[..len])
                .map_err(|_| ReadFailed)?;
            self.read = read;
        }
        let from = HEADER_BYTES + (c - self.read.first) as usize * chunk_bytes(channels);
        let len = (chunk_frames(frames, c) * 2 * channels) as usize;
        let pcm = &scratch.0[from..from + len];
        if plane == 0 {
            // SAFETY: `new`: this source alone writes it
            let overview = unsafe { &mut *self.overview };
            if c == 0 {
                overview.start(frames);
            }
            overview.feed(c * PAGE_FRAMES, pcm, channels);
        }
        fill_page(page, pcm, channels, plane);
        self.out += 1;
        Ok(Some(plane * self.planes.pages() + c))
    }
}

#[cfg(test)]
mod tests;
