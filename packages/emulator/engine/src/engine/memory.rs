//! Reading and writing guest memory and flash.

use super::*;

/// What the guest wrote to the container area of the flash since the boot.
pub struct FlashWrites {
    pub erases: u64,
    pub programs: u64,
    pub bytes: u64,
}

impl Engine {
    /// One guest longword, read without side effects.
    pub fn peek32(&mut self, addr: u32) -> EngineResult<Option<u32>> {
        self.with_runtime(|r| Ok(r.peek32(addr)))
    }

    /// Bytes of the peer CPU's private memory (its SDRAM or SRAM), read without side effects.
    pub fn peer_peek(&mut self, addr: u32, len: usize) -> EngineResult<Vec<u8>> {
        self.with_runtime(|r| {
            r.peer_private(addr, len).ok_or_else(|| {
                EngineError::bad_params("no peer CPU running, or addr outside its SDRAM and SRAM")
            })
        })
    }

    /// Writes bytes into the peer CPU's private memory (its SDRAM or SRAM).
    pub fn peer_write(&mut self, addr: u32, bytes: &[u8]) -> EngineResult<()> {
        self.with_runtime(|r| {
            r.peer_write(addr, bytes).then_some(()).ok_or_else(|| {
                EngineError::bad_params(
                    "no peer CPU running, or the range is outside its SDRAM and SRAM",
                )
            })
        })
    }

    /// Restarts the running peer CPU as the stock upload does (see `Runtime::peer_restart`).
    pub fn peer_restart(&mut self, pattern: u32, delay_ms: u64) -> EngineResult<()> {
        self.with_runtime(|r| {
            r.peer_restart(pattern, delay_ms)
                .then_some(())
                .ok_or_else(|| EngineError::bad_params("no peer CPU running"))
        })
    }

    pub fn flash_writes(&mut self) -> EngineResult<FlashWrites> {
        self.with_runtime(|r| {
            let w = r.flash_writes();
            Ok(FlashWrites {
                erases: w.erases,
                programs: w.programs,
                bytes: w.bytes,
            })
        })
    }

    /// Bytes of the model's flash.
    pub fn flash_read(&mut self, offset: usize, length: usize) -> EngineResult<Vec<u8>> {
        self.with_runtime(|r| {
            r.flash_bytes(offset, length)
                .map(<[u8]>::to_vec)
                .ok_or_else(|| EngineError::bad_params("the range is outside the 16 MiB flash"))
        })
    }

    pub fn poke32(&mut self, addr: u32, value: u32) -> EngineResult<()> {
        self.with_runtime(|r| r.poke32(addr, value).map_err(EngineError::bad_params))
    }

    /// Write a byte range of SDRAM (any alignment) with one decode-cache invalidation for the range: code written here runs as new
    /// code.
    pub fn write_ram(&mut self, addr: u32, bytes: &[u8]) -> EngineResult<()> {
        self.with_runtime(|r| r.write_ram(addr, bytes).map_err(EngineError::bad_params))
    }
}
