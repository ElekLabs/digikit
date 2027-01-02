//! The pages of one fill, on the worker task: each page of the source is sent until the DSP's acknowledgement names it. The effects are
//! passed in: the DSP end (`Link`) and the bytes (`Source`).
use crate::link::{Ack, Broken, Link, Next, PageLink, TAG_ASK};
use crate::source::{Scratch, Source, PAGE_BYTES, SCRATCH_BYTES};

/// Sleeps in one wait (an armed receiver, or one page with its resends): the bound when the block clock stands still.
const WAIT_SLEEPS: u32 = 6000;

/// Why a fill ended without its bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Failed {
    /// Nobody waits for the fill any more.
    Cancelled,
    /// The source could not read.
    Read,
    /// The DSP rejected a page's tag.
    Rejected,
    /// The DSP did not answer in time, or reported another error.
    NoAnswer,
    /// The receiver is dead: no later fill can work until a boot.
    Dead,
}

/// The buffers of a fill (all-zero bytes are valid: `.bss`).
pub struct Buffers {
    scratch: Scratch,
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
            scratch: Scratch([0; SCRATCH_BYTES]),
            page: [0; PAGE_BYTES],
        }
    }
}

/// Send the pages of `source` to the region that starts at page `first_page` of the memory.
pub fn send_pages(
    link: &mut impl Link,
    source: &mut impl Source,
    first_page: u32,
    buffers: &mut Buffers,
    cancelled: impl Fn() -> bool,
) -> Result<(), Failed> {
    let mut sender = Sender {
        wait: PageLink::new(link.blocks()),
        link,
        armed: false,
        cancelled,
    };
    loop {
        sender.check()?;
        let next = source.next_page(&mut buffers.scratch, &mut buffers.page);
        let Some(index) = next.map_err(|_| Failed::Read)? else {
            return Ok(());
        };
        sender.page(&buffers.page, first_page + index)?;
    }
}

struct Sender<'a, L: Link, C: Fn() -> bool> {
    link: &'a mut L,
    wait: PageLink,
    /// The receiver was seen armed and idle.
    armed: bool,
    cancelled: C,
}

impl<L: Link, C: Fn() -> bool> Sender<'_, L, C> {
    fn check(&self) -> Result<(), Failed> {
        if (self.cancelled)() {
            return Err(Failed::Cancelled);
        }
        Ok(())
    }

    fn look(&mut self) -> Result<Next, Failed> {
        let ack = Ack::decode(self.link.reply());
        self.wait
            .poll(self.link.blocks(), ack)
            .map_err(|broken| match broken {
                Broken::Dead => Failed::Dead,
                Broken::Tag => Failed::Rejected,
                Broken::Timeout | Broken::Receiver => Failed::NoAnswer,
            })
    }

    /// Send one page and wait for its acknowledgement. A page in flight is always settled (acknowledged or failed) before a cancel ends
    /// the fill, so the receiver's counters are known when the next fill starts.
    fn page(&mut self, page: &[u8], index: u32) -> Result<(), Failed> {
        let mut sleeps = 0;
        while !self.armed {
            self.check()?;
            match self.look()? {
                Next::Ready => self.armed = true,
                Next::Ask => {
                    self.link.send(TAG_ASK, page);
                }
                _ => {
                    sleeps += 1;
                    if sleeps > WAIT_SLEEPS {
                        return Err(Failed::NoAnswer);
                    }
                    self.link.sleep();
                }
            }
        }
        self.check()?;
        let tag = self.wait.next_tag(index);
        // a frame the port gave up is lost: the acknowledgement times out and the page is sent again
        self.link.send(tag, page);
        self.wait.sent(tag, self.link.blocks());
        for _ in 0..WAIT_SLEEPS {
            self.link.sleep();
            match self.look()? {
                Next::Acked => return Ok(()),
                Next::Resend => {
                    self.link.send(tag, page);
                    self.wait.resent(self.link.blocks());
                }
                _ => {}
            }
        }
        Err(Failed::NoAnswer)
    }
}

#[cfg(test)]
mod tests;
