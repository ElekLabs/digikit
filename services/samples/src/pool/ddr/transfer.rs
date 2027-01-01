//! One load's pages to the DSP, on the worker task: the file is read in ranges, each chunk becomes one page (mono) or two (stereo), and each
//! page is sent until the DSP's acknowledgement names it. The effects are passed in: the DSP end (`Dsp`) and the file (`Source`).
use super::allocator::{Layout, PAGE_BYTES, PAGE_FRAMES};
use super::chunks::{chunk_bytes, chunk_frames, fill_page, read_of, READ_SECTORS, SECTOR};
use super::overview::Overview;
use super::page_link::{Broken, Next, PageLink};
use super::wire::{Ack, TAG_ASK};
use dkrt_sdk::sample::HEADER_BYTES;

/// Sleeps in one wait (an armed receiver, or one page with its resends): the bound when the block clock stands still.
const WAIT_SLEEPS: u32 = 6000;

/// The DSP end of the transport, as the job reaches it.
pub trait Dsp {
    /// The block clock, 1500 a second.
    fn blocks(&self) -> u32;
    /// The `pool` words of the copy of the DSP's last reply record.
    fn reply(&self) -> [u32; 4];
    /// One frame on the link port; `false` when the port gave it up.
    fn send(&mut self, tag: u32, page: &[u8]) -> bool;
    /// Between two looks at the reply (100 us), so that other tasks run.
    fn sleep(&mut self);
}

/// The file of the load.
pub trait Source {
    /// Whole sectors from `sector` on; `false` when the card read failed.
    fn read(&mut self, sector: u32, out: &mut [u8]) -> bool;
}

/// Why a load ended without its sample.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Failed {
    /// Nobody waits for the load any more.
    Cancelled,
    /// A card read failed, or the DSP did not answer.
    Read,
    /// The DSP rejected a page's tag.
    Rejected,
    /// The receiver is dead: no later load can work until a boot.
    Dead,
}

/// The job's buffers (all-zero bytes are valid: `.bss`). The card reads into `read`, which must start on a 16-byte border.
#[repr(C, align(16))]
pub struct Buffers {
    read: [u8; READ_SECTORS * SECTOR],
    page: [u8; PAGE_BYTES],
}

impl Default for Buffers {
    fn default() -> Self {
        Self::new()
    }
}

impl Buffers {
    pub const fn new() -> Self {
        Buffers {
            read: [0; READ_SECTORS * SECTOR],
            page: [0; PAGE_BYTES],
        }
    }
}

/// Send the sample at `layout` from `source`, folding its overview on the way.
pub fn send_sample(
    dsp: &mut impl Dsp,
    source: &mut impl Source,
    layout: Layout,
    buffers: &mut Buffers,
    overview: &mut Overview,
    cancelled: impl Fn() -> bool,
) -> Result<(), Failed> {
    let mut sender = Sender {
        link: PageLink::new(dsp.blocks()),
        dsp,
        armed: false,
        cancelled,
    };
    overview.start(layout.frames);
    let total = layout.frames.div_ceil(PAGE_FRAMES);
    let mut c = 0;
    while c < total {
        sender.check()?;
        let read = read_of(layout.channels, layout.frames, c);
        let len = read.sectors as usize * SECTOR;
        if !source.read(read.sector, &mut buffers.read[..len]) {
            return Err(Failed::Read);
        }
        for j in 0..read.chunks {
            let from = HEADER_BYTES + j as usize * chunk_bytes(layout.channels);
            let pcm_len = (chunk_frames(layout.frames, c) * 2 * layout.channels) as usize;
            let pcm = &buffers.read[from..from + pcm_len];
            overview.feed(c * PAGE_FRAMES, pcm, layout.channels);
            for plane in 0..layout.channels {
                fill_page(&mut buffers.page, pcm, layout.channels, plane);
                sender.page(
                    &buffers.page,
                    layout.first_page + plane * layout.plane_pages + c,
                )?;
            }
            c += 1;
        }
    }
    Ok(())
}

struct Sender<'a, D: Dsp, C: Fn() -> bool> {
    dsp: &'a mut D,
    link: PageLink,
    /// The receiver was seen armed and idle.
    armed: bool,
    cancelled: C,
}

impl<D: Dsp, C: Fn() -> bool> Sender<'_, D, C> {
    fn check(&self) -> Result<(), Failed> {
        if (self.cancelled)() {
            return Err(Failed::Cancelled);
        }
        Ok(())
    }

    fn look(&mut self) -> Result<Next, Failed> {
        let ack = Ack::decode(self.dsp.reply());
        self.link
            .poll(self.dsp.blocks(), ack)
            .map_err(|broken| match broken {
                Broken::Dead => Failed::Dead,
                Broken::Tag => Failed::Rejected,
                Broken::Timeout | Broken::Receiver => Failed::Read,
            })
    }

    /// Send one page and wait for its acknowledgement. A page in flight is always settled (acknowledged or failed) before a cancel ends
    /// the load, so the receiver's counters are known when the next load starts.
    fn page(&mut self, page: &[u8], index: u32) -> Result<(), Failed> {
        let mut sleeps = 0;
        while !self.armed {
            self.check()?;
            match self.look()? {
                Next::Ready => self.armed = true,
                Next::Ask => {
                    self.dsp.send(TAG_ASK, page);
                }
                _ => {
                    sleeps += 1;
                    if sleeps > WAIT_SLEEPS {
                        return Err(Failed::Read);
                    }
                    self.dsp.sleep();
                }
            }
        }
        self.check()?;
        let tag = self.link.next_tag(index);
        // a frame the port gave up is lost: the acknowledgement times out and the page is sent again
        self.dsp.send(tag, page);
        self.link.sent(tag, self.dsp.blocks());
        for _ in 0..WAIT_SLEEPS {
            self.dsp.sleep();
            match self.look()? {
                Next::Acked => return Ok(()),
                Next::Resend => {
                    self.dsp.send(tag, page);
                    self.link.resent(self.dsp.blocks());
                }
                _ => {}
            }
        }
        Err(Failed::Read)
    }
}

#[cfg(test)]
mod tests;
