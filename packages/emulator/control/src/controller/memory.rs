//! Reading and writing guest memory and flash.

use super::*;

impl Controller {
    /// `mem.cf.peek {addr}`: one guest longword, read without side effects.
    pub(super) fn rpc_mem_peek(&mut self, p: &Params) -> RpcResult {
        let addr = u32::try_from(p.u64("addr")?)
            .map_err(|_| RpcError::bad_params("addr is a 32-bit byte address"))?;
        let value = self.engine.peek32(addr)?;
        Ok(json!({"addr": addr, "value": value}))
    }

    /// `mem.peer.peek {addr, len}`: bytes of the peer CPU's private memory (its SDRAM or SRAM), read without side effects, as hex.
    pub(super) fn rpc_mem_peer_peek(&mut self, p: &Params) -> RpcResult {
        let addr = u32::try_from(p.u64("addr")?)
            .map_err(|_| RpcError::bad_params("addr is a 32-bit byte address"))?;
        let len = usize::try_from(p.u64("len")?).unwrap_or(usize::MAX);
        if len == 0 || len > 65_536 {
            return Err(RpcError::bad_params("len is 1 to 65536"));
        }
        let bytes = self.engine.peer_peek(addr, len)?;
        let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        Ok(json!({"addr": addr, "len": len, "hex": hex}))
    }

    /// `mem.peer.write {addr, hex}`: write bytes into the peer CPU's private memory (its SDRAM or SRAM), at most 64 KiB per call like
    /// `mem.peer.peek`. Not part of the replay record.
    pub(super) fn rpc_mem_peer_write(&mut self, p: &Params) -> RpcResult {
        let addr = u32::try_from(p.u64("addr")?)
            .map_err(|_| RpcError::bad_params("addr is a 32-bit byte address"))?;
        let bytes = decode_hex(p.str("hex")?).map_err(RpcError::bad_params)?;
        if bytes.is_empty() || bytes.len() > 65_536 {
            return Err(RpcError::bad_params("hex is 1 to 65536 bytes"));
        }
        self.engine.peer_write(addr, &bytes)?;
        Ok(json!({"addr": addr, "len": bytes.len()}))
    }

    /// `peer.restart {pattern?, delay_ms?}`: restart the peer CPU as the stock firmware's upload does, for tests. The shared window takes `pattern` (a 32-bit word,
    /// default 0x55AA55AA, the RAM test) and then the stock fill; the peer program starts `delay_ms` (default 0) of emulated time later and writes its own mailbox words
    /// again. Not part of the replay record.
    pub(super) fn rpc_peer_restart(&mut self, p: &Params) -> RpcResult {
        let pattern = match p.opt_u64("pattern")? {
            Some(v) => {
                u32::try_from(v).map_err(|_| RpcError::bad_params("pattern is a 32-bit word"))?
            }
            None => 0x55AA_55AA,
        };
        let delay_ms = p.opt_u64("delay_ms")?.unwrap_or(0);
        self.engine.peer_restart(pattern, delay_ms)?;
        Ok(json!({"pattern": pattern, "delay_ms": delay_ms}))
    }

    /// `flash.status`: what the guest wrote to the container area of the flash since the boot (the OS upgrade): `{erases, programs, bytes}`.
    pub(super) fn rpc_flash_status(&mut self) -> RpcResult {
        let w = self.engine.flash_writes()?;
        Ok(json!({"erases": w.erases, "programs": w.programs, "bytes": w.bytes}))
    }

    /// `flash.read {offset, length}`: bytes of the model's flash as a hex string (the container is at 0x80000; at most 4 MiB per call).
    pub(super) fn rpc_flash_read(&mut self, p: &Params) -> RpcResult {
        let offset =
            usize::try_from(p.u64("offset")?).map_err(|_| RpcError::bad_params("offset"))?;
        let length =
            usize::try_from(p.u64("length")?).map_err(|_| RpcError::bad_params("length"))?;
        if length > 4 << 20 {
            return Err(RpcError::bad_params("length is at most 4 MiB"));
        }
        let bytes = self.engine.flash_read(offset, length)?;
        let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        Ok(json!({"offset": offset, "length": length, "hex": hex}))
    }

    pub(super) fn rpc_mem_poke(&mut self, p: &Params) -> RpcResult {
        let addr = u32::try_from(p.u64("addr")?)
            .map_err(|_| RpcError::bad_params("addr is a 32-bit byte address"))?;
        let value = u32::try_from(p.u64("value")?)
            .map_err(|_| RpcError::bad_params("value is a 32-bit word"))?;
        self.engine.poke32(addr, value)?;
        Ok(json!({"addr": addr, "value": value}))
    }

    /// `mem.cf.write {addr, hex}`: write a byte range of SDRAM (any alignment) in one call, with one decode-cache invalidation for
    /// the range: code written here runs as new code. Not part of the replay record.
    pub(super) fn rpc_mem_write(&mut self, p: &Params) -> RpcResult {
        let addr = u32::try_from(p.u64("addr")?)
            .map_err(|_| RpcError::bad_params("addr is a 32-bit byte address"))?;
        let bytes = decode_hex(p.str("hex")?).map_err(RpcError::bad_params)?;
        self.engine.write_ram(addr, &bytes)?;
        Ok(json!({"addr": addr, "len": bytes.len()}))
    }
}
