//! The ColdFire code the loader writes and reads: the opcodes of a patch (`jmp.l` and `nop`) and a big-endian word read from code. The installer and the relay pool share them.
use dkrt_abi::package_platform::PackagePlatform;

/// `jmp.l` and `nop`, as big-endian words.
pub(super) const JMP_L: u16 = 0x4ef9;
pub(super) const NOP: u16 = 0x4e71;

/// The big-endian word of code at `addr`.
pub(super) unsafe fn word<P: PackagePlatform>(p: &P, addr: u32) -> u32 {
    let mut b = [0u8; 4];
    p.read_code(addr, &mut b);
    u32::from_be_bytes(b)
}
