//! A made-up SampleStore and the card files its reader opens, for the host tests of the service over a SampleStore storage: the store takes every call at once and keeps no PCM,
//! the reader serves native sample files from memory.
use core::ffi::{c_void, CStr};
use dkrt_abi::store_reader::StoreReader;
use dkrt_sdk::sample::RATE;
use dkrt_sdk::sample_store::{SampleStore, MAGIC, MAJOR, MINOR};
use dkrt_sdk::DkrtStoreFile;
use std::cell::{Cell, RefCell};

std::thread_local! {
    static FILES: RefCell<Vec<(&'static str, Vec<u8>)>> = const { RefCell::new(Vec::new()) };
    static TOKENS: Cell<u32> = const { Cell::new(0) };
}

/// The layout of `sample_store.h` on the host (the sdk's own test checks it against the header).
#[repr(C)]
struct StoreTable {
    magic: u32,
    major: u16,
    minor: u16,
    size: u32,
    entries: u16,
    flags: u16,
    heap_bytes: u32,
    chunk_frames: u32,
    ctx: *mut c_void,
    reserve: unsafe extern "C" fn(*mut c_void, u32, u32, u32, u32, u32, *mut u32) -> i32,
    write: unsafe extern "C" fn(*mut c_void, u32, u32, u32, u32, *const i16, u32) -> i32,
    publish: unsafe extern "C" fn(*mut c_void, u32, u32, u32) -> i32,
    clear: unsafe extern "C" fn(*mut c_void, u32, u32) -> i32,
    free: unsafe extern "C" fn(*mut c_void, *mut u32) -> i32,
    epoch: unsafe extern "C" fn(*mut c_void) -> u32,
}

#[repr(C)]
struct ReaderTable {
    magic: u32,
    version: u32,
    open: unsafe extern "C" fn(*const u8, *mut DkrtStoreFile) -> i32,
    read: unsafe extern "C" fn(*const DkrtStoreFile, u32, u32, *mut u8) -> i32,
    close: unsafe extern "C" fn(i32),
}

unsafe extern "C" fn reserve(
    _: *mut c_void,
    _: u32,
    _: u32,
    _: u32,
    _: u32,
    _: u32,
    token: *mut u32,
) -> i32 {
    TOKENS.with(|t| {
        t.set(t.get() + 1);
        *token = t.get();
    });
    0
}
unsafe extern "C" fn write(
    _: *mut c_void,
    _: u32,
    _: u32,
    _: u32,
    _: u32,
    _: *const i16,
    _: u32,
) -> i32 {
    0
}
unsafe extern "C" fn publish(_: *mut c_void, _: u32, _: u32, _: u32) -> i32 {
    0
}
unsafe extern "C" fn clear(_: *mut c_void, _: u32, _: u32) -> i32 {
    0
}
unsafe extern "C" fn free(_: *mut c_void, frames: *mut u32) -> i32 {
    *frames = 1 << 20;
    0
}
unsafe extern "C" fn epoch(_: *mut c_void) -> u32 {
    1
}

unsafe extern "C" fn open(path: *const u8, out: *mut DkrtStoreFile) -> i32 {
    let path = CStr::from_ptr(path.cast()).to_string_lossy();
    FILES.with(|f| {
        let files = f.borrow();
        match files.iter().position(|(name, _)| path.ends_with(name)) {
            Some(i) => {
                (*out).first = i as u32 + 1;
                (*out).size = files[i].1.len() as u32;
                i as i32 + 1
            }
            None => dkrt_sdk::E_NOT_FOUND,
        }
    })
}
unsafe extern "C" fn read(
    file: *const DkrtStoreFile,
    sector: u32,
    count: u32,
    dst: *mut u8,
) -> i32 {
    FILES.with(|f| {
        let files = f.borrow();
        let data = &files[(*file).first as usize - 1].1;
        let from = sector as usize * 512;
        for i in 0..count as usize * 512 {
            *dst.add(i) = data.get(from + i).copied().unwrap_or(0);
        }
        0
    })
}
unsafe extern "C" fn close(_: i32) {}

/// A mono native sample file: frame `i` has the value `pcm[i]`.
pub fn native(pcm: &[i16]) -> Vec<u8> {
    let mut f = vec![0u8; 64];
    f[4..8].copy_from_slice(&(pcm.len() as u32 * 2).to_be_bytes());
    f[8..12].copy_from_slice(&RATE.to_be_bytes());
    for v in pcm {
        f.extend(v.to_be_bytes());
    }
    f.extend([0u8; 16]);
    f
}

/// Put `native(pcm)` on the store's card as `name`.
#[allow(dead_code)] // the contract fixture asks for files that are not there
pub fn add_file(name: &'static str, pcm: &[i16]) {
    FILES.with(|files| files.borrow_mut().push((name, native(pcm))));
}

/// The store and the reader, for `Samples::on_store`.
pub fn store() -> (SampleStore, StoreReader) {
    let store = Box::leak(Box::new(StoreTable {
        magic: MAGIC,
        major: MAJOR,
        minor: MINOR,
        size: core::mem::size_of::<StoreTable>() as u32,
        entries: 4,
        flags: 0,
        heap_bytes: 1 << 20,
        chunk_frames: 224,
        ctx: core::ptr::null_mut(),
        reserve,
        write,
        publish,
        clear,
        free,
        epoch,
    }));
    let reader = Box::leak(Box::new(ReaderTable {
        magic: 0x444b_5352,
        version: 1,
        open,
        read,
        close,
    }));
    // SAFETY: the tables have the layouts the two readers check
    unsafe {
        (
            SampleStore::from_info((store as *const StoreTable).cast()).expect("store table"),
            StoreReader::from_table((reader as *const ReaderTable).cast()).expect("reader table"),
        )
    }
}
