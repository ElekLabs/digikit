//! The claim of the device: `RuntimeMemory` over the firmware's heap. The boot is the only caller of `claim_for_device` (the arena) and `claim_relay_pool` (the relay pool, after it); the package block is
//! claimed later by stage 1's placer, which the boot hands the same `RuntimeMemory` (`boot_memory()`). A refusal leaves the memory empty and the boot runs core-only.

use super::runtime_memory::boot_memory;
use super::MemoryRefusal;

/// Bytes of the relay block: `RELAY_SITES` entries of `RELAY_ENTRY_BYTES`, then `RELAY_ROWS` cells of `RELAY_ROW_BYTES` (`[limits.format]` of sdk/sdk.toml; the layouts are `package/loader/relay/`'s).
const RELAY_POOL_BYTES: u32 = dkheader::RELAY_SITES * dkheader::RELAY_ENTRY_BYTES
    + dkheader::RELAY_ROWS * dkheader::RELAY_ROW_BYTES;

/// Claim the arena from the firmware's heap. Once, at boot. A refused arena is the error. A heap whose size cannot be read is reported: every block is then zeroed, so a project load is slow
/// (`ZeroLimit`).
pub(crate) unsafe fn claim_for_device() -> Result<(), MemoryRefusal> {
    boot_memory().claim_arena()?;
    if boot_memory().zeroes_every_size() {
        crate::state::log_at(
            dkrt_sdk::logk::L_WARN as u32,
            b"heap size unknown\0".as_ptr(),
            0,
        );
    }
    Ok(())
}

/// Claim the relay pool from the firmware's heap, after the arena. Once, at boot. A refused relay pool is reported and leaves the pool empty (no relay hook can then be installed: the loader
/// answers `E_MISSING`), the arena whole.
pub(crate) unsafe fn claim_relay_pool() {
    if let Err(refusal) = boot_memory().claim_relay(RELAY_POOL_BYTES) {
        refusal.report();
        crate::state::log_at(
            dkrt_sdk::logk::L_WARN as u32,
            b"relay pool absent\0".as_ptr(),
            refusal.code(),
        );
    }
}
