//! The peer CPU's program as an address space of its own.
//!
//! The second ColdFire CPU of a two-CPU device (section 7 of its container) runs its program at the same addresses as MAIN's image, so one address names
//! two different byte runs. An anchor says which one (`space` of the port, [`crate::port::Space`]); `Mem` reads a peer-space anchor from this image
//! and a main-space anchor from MAIN's. The peer program is read-only: patchkit never changes section 7.

use crate::error::*;

/// The decoded program of the `cf2` section and the address it loads at (`[container] cf2_base` of the device file).
pub(super) struct PeerImage {
    bytes: Vec<u8>,
    base: u64,
}

impl PeerImage {
    pub(super) fn new(bytes: Vec<u8>, base: u64) -> PeerImage {
        PeerImage { bytes, base }
    }

    /// The peer program of `fw`: the `cf2` section of its device at `cf2_base`; `None` when the device has no peer program or does not say where it loads.
    pub(super) fn of(fw: &crate::firmware::Firmware) -> Option<PeerImage> {
        let c = fw.device.container();
        let sec = fw.section(c.cf2?)?;
        Some(PeerImage::new(sec.data.clone(), u64::from(c.cf2_base?)))
    }

    /// Where the program is: its load address and its length in bytes.
    pub(super) fn extent(&self) -> (u64, u64) {
        (self.base, self.bytes.len() as u64)
    }

    pub(super) fn read(&self, addr: u64, len: u64) -> Result<Vec<u8>> {
        let end = addr.checked_add(len);
        match (addr.checked_sub(self.base), end) {
            (Some(o), Some(e)) if e - self.base <= self.bytes.len() as u64 => {
                Ok(self.bytes[o as usize..(e - self.base) as usize].to_vec())
            }
            _ => Err(err!(
                "peer {addr:#x}+{len}: outside the peer program ({:#x}+{})",
                self.base,
                self.bytes.len()
            )),
        }
    }
}
