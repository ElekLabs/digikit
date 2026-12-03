//! The layout check of a `register` section, shared by the runtime's registry walker and the service contract suite (`dkrt-test-support`). It is not a boundary file
//! of the service ABI (`SVC_ABI_FILES`): the services call nothing of it.
use crate::mem::rd32;
use dkrt_sdk::{E_FORMAT, E_REG_DEVICE, OK};

const REG_MAGIC: u32 = 0x444b_5247; // "DKRG"
/// The version of the section: 2 has the record head of the owning service and a local kind (version 1 had a global kind and a 32-bit length).
pub const VERSION: u32 = 2;
/// Bytes of a record head: u32 service hash, u16 local kind, u16 length (the head included).
pub const RECORD_HEAD: usize = 8;

/// The layout check of a `register` section of `size` bytes (not 0): the header, the device, the number of records, and for each record a service and a local kind with a length
/// (`len_of(service, kind)`: `None` for a kind that service did not declare) and that length exactly, up to the end of the section. Nothing is written. The registry walker of the
/// runtime and the service contract suite both call it, so the suite checks what the loader checks.
pub unsafe fn check_layout(
    reg: *const u8,
    size: u32,
    device: u32,
    len_of: impl Fn(u32, u32) -> Option<u32>,
) -> i32 {
    if size < 16 || rd32(reg) != REG_MAGIC || rd32(reg.add(4)) != VERSION {
        return E_FORMAT;
    }
    if rd32(reg.add(8)) != device {
        return E_REG_DEVICE;
    }
    // no count bound of its own: every record is at least a head, so the count cannot exceed what the section's bytes hold (the walk below checks the exact length)
    let n = rd32(reg.add(12));
    if n > (size - 16) / RECORD_HEAD as u32 {
        return E_FORMAT;
    }
    let mut at: u32 = 16;
    let mut i = 0;
    while i < n {
        if at > size || size - at < RECORD_HEAD as u32 {
            return E_FORMAT;
        }
        let service = rd32(reg.add(at as usize));
        let kind_len = rd32(reg.add(at as usize + 4));
        let (kind, len) = (kind_len >> 16, kind_len & 0xffff);
        let want = match len_of(service, kind) {
            Some(want) => want,
            None => return E_FORMAT,
        };
        if len != want || size - at < len {
            return E_FORMAT;
        }
        at += len;
        i += 1;
    }
    if at != size {
        return E_FORMAT;
    }
    OK
}

#[cfg(test)]
mod tests;
