//! A fake of the card store with its leases, and of the sample files on it.
use dkrt_abi::store_reader::StoreReader;
use dkrt_sdk::DkrtStoreFile;
use std::boxed::Box;
use std::cell::RefCell;
use std::ffi::CStr;
use std::thread_local;
use std::vec::Vec;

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
