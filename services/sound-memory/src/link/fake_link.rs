//! A fake of the DSP end: the receiver's rules and its acknowledgement, on a clock that the sender's calls advance.
use crate::link::{
    tag_last, Link, ACK_MAGIC, ACK_VERSION, ACK_XOR, ERR_SEQ, ERR_TAG, TAG_ASK, TAG_PAGE,
};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::vec::Vec;

/// Microseconds of one DSP block, of one frame on the port and of one sleep.
const BLOCK_US: u64 = 667;
const SEND_US: u64 = 300;
const SLEEP_US: u64 = 100;
/// `PR_REPORT_BLOCKS` of the DSP source.
const REPORT_BLOCKS: u64 = 750;
/// Pages of the fake range.
pub const PAGES: u32 = 256;

#[derive(Default)]
pub struct Receiver {
    pub us: u64,
    /// 0 unarmed, 1 armed, 2 after an error, 3 dead.
    pub status: u32,
    error: u32,
    errcount: u32,
    pub count: u32,
    last: u32,
    asked_until: u64,
    /// The tags of the pages that went out, and how often the sender asked.
    pub tags: Vec<u32>,
    pub asks: u32,
    pub pages: BTreeMap<u32, Vec<u8>>,
    /// Faults: lose the next frames, reject the next page, show no reply until this time, break the checksum.
    pub drop: u32,
    /// Lose the next requests: nothing answers them, as when no receiver was in the port's slot.
    pub lost_asks: u32,
    pub reject: bool,
    pub silent_from_page: Option<(usize, u64)>,
    silent_until: u64,
    pub garble: bool,
}

impl Receiver {
    fn take(&mut self, tag: u32, page: &[u8]) {
        if self.status == 0 {
            return;
        }
        if tag == TAG_ASK && self.lost_asks > 0 {
            self.lost_asks -= 1;
            return;
        }
        self.asked_until = self.us / BLOCK_US + REPORT_BLOCKS;
        if tag == TAG_ASK {
            self.asks += 1;
            return;
        }
        self.tags.push(tag);
        if let Some((n, us)) = self.silent_from_page {
            if self.tags.len() == n {
                self.silent_until = self.us + us;
            }
        }
        if self.drop > 0 {
            self.drop -= 1;
            return;
        }
        let index = tag & 0xf_ffff;
        let seq = |t: u32| (t >> 20) & 0xff;
        let error = if core::mem::take(&mut self.reject) || index >= PAGES {
            ERR_TAG
        } else if tag != self.last && seq(tag) != (seq(self.last) + 1) & 0xff {
            ERR_SEQ
        } else {
            0
        };
        if error != 0 {
            (self.status, self.error) = (2, error);
            self.errcount += 1;
            return;
        }
        self.pages.insert(index, page.to_vec());
        if tag != self.last {
            self.count += 1;
            self.last = tag;
        }
        (self.status, self.error) = (1, 0);
    }

    fn words(&self) -> [u32; 4] {
        if self.us / BLOCK_US >= self.asked_until || self.us < self.silent_until {
            return [0x5a5a_5a5a; 4];
        }
        let mut h = [
            ACK_MAGIC,
            ACK_VERSION,
            self.status as u16,
            (self.error | self.errcount << 8) as u16,
            self.count as u16,
            (self.count >> 16) as u16,
            tag_last(self.last) as u16,
            0,
        ];
        h[7] = h[..7].iter().fold(0u16, |s, &x| s.wrapping_add(x)) ^ ACK_XOR;
        h[7] ^= u16::from(self.garble);
        core::array::from_fn(|i| u32::from(h[2 * i]) | u32::from(h[2 * i + 1]) << 16)
    }
}

/// An armed receiver, shared by the test and the job that sends to it.
#[derive(Clone)]
pub struct FakeLink(Arc<Mutex<Receiver>>);

impl FakeLink {
    pub fn armed() -> Self {
        FakeLink(Arc::new(Mutex::new(Receiver {
            status: 1,
            last: TAG_PAGE,
            ..Receiver::default()
        })))
    }

    pub fn receiver(&self) -> MutexGuard<'_, Receiver> {
        self.0.lock().unwrap()
    }
}

impl Link for FakeLink {
    fn blocks(&self) -> u32 {
        (self.receiver().us / BLOCK_US) as u32
    }
    fn reply(&self) -> [u32; 4] {
        self.receiver().words()
    }
    fn send(&mut self, tag: u32, page: &[u8]) -> bool {
        let mut r = self.receiver();
        r.us += SEND_US;
        r.take(tag, page);
        true
    }
    fn sleep(&mut self) {
        self.receiver().us += SLEEP_US;
    }
}
