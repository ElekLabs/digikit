//! The header of the file: the fields that name the project, and why a file is ignored.
use super::*;
use dkrt_sdk::settings::{get16, get32, put16, put32};

/// The fields of the header that name the project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Head {
    pub device: u16,
    pub slot: u8,
    pub name_len: u8,
    pub name: [u8; 16],
    pub stamp: u32,
    pub counter: u32,
    pub used: u32,
    /// The crc32 the file carries: with `counter`, what tells two contents apart (`identity`).
    pub crc: u32,
}

/// Why a file is not used (the reason word of `PROJECT_IGNORED`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ignore {
    /// A bad crc32, magic, bounds or section.
    Format = 1,
    /// A file of another device.
    Device = 2,
    /// A version this service does not read.
    Version = 3,
    /// The file's save stamp is not the slot's.
    Stamp = 4,
    /// Not a file's reason: the store refused the listing of the slot's files, so the project could not be bound.
    Store = 5,
    /// Not a file's reason: a stock save into the slot whose load failed was skipped (it has no image to write, and its files stay as they are).
    SaveSkipped = 6,
    /// Not a file's reason: a stock save was dropped because its hook could not read the live project, or because it was of a project whose image was never here (loaded and left
    /// between two passes). Nothing is written and the slot's file stays the one that matches.
    SaveNoRecord = 7,
    /// Not a file's reason: the state of the old copy did not survive a reload of the service file (the bytes did not parse or hold a value the file checks refuse), so the project is unbound.
    CarryDropped = 8,
    // 9, 11 and 12 are retired: logs of an older build may carry them.
    /// Not a file's reason: the queue of loads and saves was full and its oldest event (a load or a save of this slot) was dropped.
    QueueFull = 10,
    /// Not a file's reason: the record part's callback answered an error other than "not found" (the log's status word is the answer, the first word the event). The part stays registered.
    PartFailed = 13,
    /// Not a file's reason: a stock save was written, but the record part was not asked for it (the log's status word is the stamp of the save): the file holds the part's bytes of before.
    PartNotAsked = 14,
}

/// The toast word of a save that was given up or not written. It is no reason of `PROJECT_IGNORED` (the log says the cause of each case); `Env::toast` takes it beside the `Ignore` reasons,
/// and it is above all of them.
pub const TOAST_SAVE_FAILED: u32 = 0x100;

/// The toast word of a save that was written with the part's bytes of before it (`PartNotAsked`).
pub const TOAST_PART_NOT_SAVED: u32 = 0x101;

/// The header of `b` as it stands (no checks; `b` holds at least `HEADER` bytes).
pub fn head_of(b: &[u8]) -> Head {
    let mut name = [0u8; 16];
    let mut i = 0;
    while i < 16 {
        name[i] = b[O_NAME + i];
        i += 1;
    }
    Head {
        device: get16(b, O_DEVICE) as u16,
        slot: b[O_SLOT],
        name_len: b[O_NAME_LEN],
        name,
        stamp: get32(b, O_STAMP),
        counter: get32(b, FMT.o_seq()),
        used: get32(b, FMT.o_used()),
        crc: get32(b, FMT.o_crc()),
    }
}

/// Write the fields of `h` that name the project (not `used`, and not the crc32: `seal` does).
pub fn set_head(b: &mut [u8], h: &Head) {
    put16(b, O_DEVICE, h.device as u32);
    b[O_SLOT] = h.slot;
    b[O_NAME_LEN] = h.name_len;
    let mut i = 0;
    while i < 16 {
        b[O_NAME + i] = h.name[i];
        i += 1;
    }
    put32(b, O_STAMP, h.stamp);
}

/// Make `b` an empty image for this project: the header and no section.
pub fn reset(b: &mut [u8], device: u16, slot: u8, name: &[u8; 16], stamp: u32) {
    FMT.init(b, 0);
    let mut n = 16;
    while n > 0 && (name[n - 1] == 0) {
        n -= 1;
    }
    set_head(
        b,
        &Head {
            device,
            slot,
            name_len: n as u8,
            name: *name,
            stamp,
            counter: 0,
            used: HEADER as u32,
            crc: 0,
        },
    );
}

/// The write counter and the crc32 of a file's header: two files that agree on both hold the same bytes (the crc32 covers the counter). `b` holds a whole file.
pub fn identity(b: &[u8]) -> (u32, u32) {
    let head = head_of(b);
    (head.counter, head.crc)
}

/// Set the write counter and the crc32 of an image whose bytes are final.
pub fn seal(b: &mut [u8], counter: u32) {
    FMT.seal(b, counter);
}
