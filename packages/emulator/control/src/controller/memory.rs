//! Reading and writing guest memory and flash.

use super::*;

/// The most longwords one `mem.cf.peek` reads: the request is answered between two run chunks.
const MAX_PEEK_WORDS: u64 = 4096;

impl Controller {
    /// `mem.cf.peek {addr, words?}`: one guest longword, or `words` of them from `addr` on, read without side effects.
    pub(super) fn rpc_mem_peek(&mut self, p: &Params) -> RpcResult {
        let addr = u32::try_from(p.u64("addr")?)
            .map_err(|_| RpcError::bad_params("addr is a 32-bit byte address"))?;
        let Some(words) = p.opt_u64("words")? else {
            let value = self.engine.peek32(addr)?;
            return Ok(json!({"addr": addr, "value": value}));
        };
        if !(1..=MAX_PEEK_WORDS).contains(&words) {
            return Err(RpcError::bad_params(format!(
                "words is 1 to {MAX_PEEK_WORDS}, not {words}"
            )));
        }
        let values = (0..words as u32)
            .map(|word| self.engine.peek32(addr.wrapping_add(4 * word)))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(json!({"addr": addr, "values": values}))
    }

    /// `mem.cf.sample {addrs, every, count, timeout_wall_s?}`: a job that reads the guest longwords at `addrs` `count` times, the first
    /// read now and then one every `every` base-rate instructions of emulated time (132000 a millisecond), and answers with the series
    /// `{addrs, samples: [{at, values: [longword | null]}]}` (`at` in the same unit). The reads are taken inside the run, with no round trip
    /// between them.
    pub(super) fn rpc_mem_sample(
        &mut self,
        p: &Params,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        if !self.engine.has_runtime() {
            return no_firmware();
        }
        let addrs = p
            .get("addrs")
            .and_then(Value::as_array)
            .ok_or_else(|| RpcError::bad_params("addrs is an array of 32-bit byte addresses"))?
            .iter()
            .map(|a| a.as_u64().and_then(|a| u32::try_from(a).ok()))
            .collect::<Option<Vec<u32>>>()
            .ok_or_else(|| RpcError::bad_params("addrs is an array of 32-bit byte addresses"))?;
        let every = p.u64("every")?;
        let count = p.u64("count")?;
        let wall = p.opt_f64("timeout_wall_s")?;
        self.start_job(reply, |engine| {
            engine.start_sampling(addrs, every, count, wall)
        })?;
        Ok(None)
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
