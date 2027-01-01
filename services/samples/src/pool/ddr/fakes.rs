//! Fakes of the two ends a load has: the DSP (the receiver's rules and its acknowledgement, on a clock that the sender's calls advance)
//! and the card store with its leases.
use super::transfer::Dsp;
use super::wire::{self, TAG_ASK};
use dkrt_abi::store_reader::StoreReader;
use dkrt_sdk::DkrtStoreFile;
use std::boxed::Box;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::CStr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread_local;
use std::vec::Vec;

/// Microseconds of one DSP block, of one frame on the port and of one sleep.
const BLOCK_US: u64 = 667;
const SEND_US: u64 = 300;
const SLEEP_US: u64 = 100;
/// `SP_REPORT_BLOCKS` of the DSP source.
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
            wire::ERR_TAG
        } else if tag != self.last && seq(tag) != (seq(self.last) + 1) & 0xff {
            wire::ERR_SEQ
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
            wire::ACK_MAGIC,
            wire::ACK_VERSION,
            self.status as u16,
            (self.error | self.errcount << 8) as u16,
            self.count as u16,
            (self.count >> 16) as u16,
            wire::tag_last(self.last) as u16,
            0,
        ];
        h[7] = h[..7].iter().fold(0u16, |s, &x| s.wrapping_add(x)) ^ wire::ACK_XOR;
        h[7] ^= u16::from(self.garble);
        core::array::from_fn(|i| u32::from(h[2 * i]) | u32::from(h[2 * i + 1]) << 16)
    }
}

/// An armed receiver, shared by the test and the job that sends to it.
#[derive(Clone)]
pub struct FakeDsp(Arc<Mutex<Receiver>>);

impl FakeDsp {
    pub fn armed() -> Self {
        FakeDsp(Arc::new(Mutex::new(Receiver {
            status: 1,
            last: wire::TAG_PAGE,
            ..Receiver::default()
        })))
    }

    pub fn receiver(&self) -> MutexGuard<'_, Receiver> {
        self.0.lock().unwrap()
    }
}

impl Dsp for FakeDsp {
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

/// A stereo or mono native sample file: sample `channel` of frame `i` is `sample(seed, i, channel)`.
pub fn file(seed: u32, frames: u32, channels: u32) -> Vec<u8> {
    let mut f = std::vec![0u8; 64];
    f[1] = channels as u8 - 1;
    f[4..8].copy_from_slice(&(frames * 2 * channels).to_be_bytes());
    f[8..12].copy_from_slice(&48_000u32.to_be_bytes());
    for i in 0..frames {
        for c in 0..channels {
            f.extend(sample(seed, i, c).to_be_bytes());
        }
    }
    f
}

pub fn sample(seed: u32, frame: u32, channel: u32) -> i16 {
    (seed.wrapping_mul(2579) ^ frame.wrapping_mul(31) ^ (channel * 0x1234)) as i16
}

#[derive(Default)]
struct Card {
    files: Vec<(&'static str, Vec<u8>)>,
    pub leases: i32,
    reads: u32,
    fail_read_at: Option<u32>,
}

thread_local! {
    static CARD: RefCell<Card> = RefCell::new(Card::default());
}

/// The fake store's content hash (FNV-1a).
fn digest(data: &[u8]) -> u32 {
    data.iter().fold(0x811c_9dc5, |h, &b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

unsafe extern "C" fn open(path: *const u8, out: *mut DkrtStoreFile) -> i32 {
    let path = CStr::from_ptr(path.cast()).to_string_lossy();
    CARD.with_borrow_mut(|card| {
        let Some(i) = card.files.iter().position(|(name, _)| *name == path) else {
            return dkrt_sdk::E_NOT_FOUND;
        };
        (*out).first = i as u32 + 1;
        (*out).size = card.files[i].1.len() as u32;
        (*out).sha = [0; 32];
        (&mut (*out).sha)[..4].copy_from_slice(&digest(&card.files[i].1).to_be_bytes());
        card.leases += 1;
        i as i32 + 1
    })
}

unsafe extern "C" fn read(
    file: *const DkrtStoreFile,
    sector: u32,
    count: u32,
    dst: *mut u8,
) -> i32 {
    CARD.with_borrow_mut(|card| {
        card.reads += 1;
        if card.fail_read_at == Some(card.reads) {
            return dkrt_sdk::E_READ;
        }
        let data = &card.files[(*file).first as usize - 1].1;
        for i in 0..count as usize * 512 {
            *dst.add(i) = data.get(sector as usize * 512 + i).copied().unwrap_or(0);
        }
        0
    })
}

unsafe extern "C" fn close(_: i32) {
    CARD.with_borrow_mut(|card| card.leases -= 1);
}

#[repr(C)]
struct ReaderTable {
    magic: u32,
    version: u32,
    open: unsafe extern "C" fn(*const u8, *mut DkrtStoreFile) -> i32,
    read: unsafe extern "C" fn(*const DkrtStoreFile, u32, u32, *mut u8) -> i32,
    close: unsafe extern "C" fn(i32),
}

/// The reader of this thread's card.
pub fn reader() -> StoreReader {
    let table = Box::leak(Box::new(ReaderTable {
        magic: 0x444b_5352,
        version: 1,
        open,
        read,
        close,
    }));
    // SAFETY: the table has the layout the reader checks
    unsafe { StoreReader::from_table((table as *const ReaderTable).cast()).unwrap() }
}

/// Put `data` on the card as `name`, or replace it.
pub fn put(name: &'static str, data: Vec<u8>) {
    CARD.with_borrow_mut(
        |card| match card.files.iter_mut().find(|(n, _)| *n == name) {
            Some(file) => file.1 = data,
            None => card.files.push((name, data)),
        },
    );
}

pub fn leases() -> i32 {
    CARD.with_borrow(|card| card.leases)
}

pub fn reads() -> u32 {
    CARD.with_borrow(|card| card.reads)
}

/// The card's `n`th read from now on the start of the test fails.
pub fn fail_read(n: u32) {
    CARD.with_borrow_mut(|card| card.fail_read_at = Some(n));
}
