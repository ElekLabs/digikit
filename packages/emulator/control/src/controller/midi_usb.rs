//! MIDI and USB requests: bytes in and out, bulk transfers and the control and PHY state.

use super::*;

impl Controller {
    /// `midi.in {bytes | file, period?}` queues bytes on the MIDI DIN input (UART9), one per `period` instructions
    /// (default 42,240: the 31250 baud wire rate; 0 = as fast as the firmware takes its interrupts).
    /// `midi.usb.in {bytes | file, chunk?, period?, epoch?}` hands the bytes to the firmware's USB MIDI receive callback (USB itself is not
    /// modelled; docs/CONTROL.md) in calls of `chunk` bytes (1 to 384, default 64) `period` instructions apart (default 132,000, a
    /// full-speed frame; 16,500 is a high-speed microframe). `bytes` is a hex string (spaces allowed) or an array of numbers.
    /// When given, `epoch` requires the same idle runtime before any bytes are queued.
    pub(super) fn rpc_midi_in(&mut self, method: &str, p: &Params) -> RpcResult {
        let usb = method == "midi.usb.in";
        if usb && let Some(epoch) = p.opt_u64("epoch")? {
            if epoch != self.engine.epoch {
                return Err(RpcError::new(code::STALE_SESSION, "stale emulator epoch"));
            }
            if self.engine.reset_pending
                || self.patch_job.is_some()
                || self.card_job.is_some()
                || self.engine.job.is_some()
            {
                return Err(self.busy("sending USB MIDI"));
            }
        }
        let data = bytes_param(p)?;
        let period = p
            .opt_u64("period")?
            .unwrap_or(elektron_native_boot::midi::WIRE_PERIOD);
        let usb_chunk = p.opt_u64("chunk")?.map(|n| n as usize);
        let usb_period = p.opt_u64("period")?;
        let queued = self.with_runtime(|r| {
            if usb {
                r.usb_midi_in_paced(&data, usb_chunk, usb_period)
            } else {
                r.midi_in(&data, period)
            }
            .map_err(RpcError::bad_params)
        })?;
        Ok(json!({"bytes": data.len(), "queued": queued}))
    }

    /// `midi.out {file?}` returns (and clears) the bytes the firmware sent on MIDI DIN since the last call as a
    /// hex string; `midi.usb.out` the bytes it handed to the USB MIDI transmit function. The first
    /// `midi.usb.out` or `midi.usb.in` starts the USB capture. `file` also writes them raw.
    pub(super) fn rpc_midi_out(&mut self, method: &str, p: &Params) -> RpcResult {
        let usb = method == "midi.usb.out";
        let (bytes, status) = self.with_runtime(|r| {
            if usb {
                r.usb_midi_watch().map_err(RpcError::bad_params)?;
            }
            let bytes = if usb {
                r.take_usb_out()
            } else {
                r.take_midi_out()
            };
            Ok((bytes, r.midi_status()))
        })?;
        if let Some(path) = p.opt_str("file")? {
            std::fs::write(path, &bytes).map_err(|e| RpcError::io(format!("{path}: {e}")))?;
        }
        let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        Ok(json!({"bytes": bytes.len(), "hex": hex, "status": status}))
    }

    /// `usb.bulk.in {bytes | file, period?, connect?, zlp?}`: a host message on the vendor bulk endpoint (EP2 OUT of `core/usb-bulk`; docs/CONTROL.md).
    /// It is delivered through the dTDs the guest has queued (the adapter's completion callbacks run at interrupt level), `period` instructions
    /// apart (default 49,500, one 16 KiB high-speed transfer); with no dTD queued the host is NAKed and the message waits. `connect` is the address of
    /// the adapter's connect callback (`usb_bulk_connect` of the patch plan), called first: the bus reset after the enumeration is not modelled.
    pub(super) fn rpc_bulk_in(&mut self, p: &Params) -> RpcResult {
        let data = if p.get("bytes").is_none() && p.opt_str("file")?.is_none() {
            vec![]
        } else {
            bytes_param(p)?
        };
        let period = p.opt_u64("period")?;
        let zlp = p.opt_bool("zlp")?;
        let connect = p
            .opt_u64("connect")?
            .map(|a| {
                u32::try_from(a).map_err(|_| RpcError::bad_params("connect is a 32-bit address"))
            })
            .transpose()?;
        let queued = self.with_runtime(|r| {
            r.usb_bulk_in(&data, period, connect, zlp)
                .map_err(RpcError::bad_params)
        })?;
        Ok(json!({"bytes": data.len(), "queued": queued}))
    }

    /// `usb.bulk.out {file?}` returns (and clears) what the guest queued on EP2 IN since the last call, as a hex string. The first `usb.bulk.in` or
    /// `usb.bulk.out` starts the capture. `file` also writes the bytes raw.
    pub(super) fn rpc_bulk_out(&mut self, p: &Params) -> RpcResult {
        let (bytes, status) = self.with_runtime(|r| {
            r.usb_bulk_watch().map_err(RpcError::bad_params)?;
            Ok((r.take_bulk_out(), r.midi_status()))
        })?;
        if let Some(path) = p.opt_str("file")? {
            std::fs::write(path, &bytes).map_err(|e| RpcError::io(format!("{path}: {e}")))?;
        }
        let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        Ok(json!({"bytes": bytes.len(), "hex": hex, "status": status}))
    }

    /// `usb.ctrl {setup, setup_addr, call, send}`: one control request to the firmware's EP0 handling (docs/CONTROL.md). Runs the emulator until the
    /// setup handler `call` has returned. Result: `sends`, every entry to `send` in order as `{len, bytes}` (hex; empty array if `send` was not entered), and `stalled`.
    pub(super) fn rpc_usb_ctrl(&mut self, p: &Params) -> RpcResult {
        let addr = |key: &str| -> Result<u32, RpcError> {
            let v = p
                .opt_u64(key)?
                .ok_or_else(|| RpcError::bad_params(format!("{key} is required")))?;
            u32::try_from(v).map_err(|_| RpcError::bad_params(format!("{key} is a 32-bit address")))
        };
        let setup = p
            .opt_str("setup")?
            .ok_or_else(|| RpcError::bad_params("setup is required"))?;
        let setup: [u8; 8] = decode_hex(setup)
            .map_err(RpcError::bad_params)?
            .try_into()
            .map_err(|_| RpcError::bad_params("setup is 8 bytes (16 hex digits)"))?;
        let (setup_addr, call, send) = (addr("setup_addr")?, addr("call")?, addr("send")?);
        let (sent, stalled) = self.with_runtime(|r| {
            r.usb_ctrl(setup, setup_addr, call, send)
                .map_err(RpcError::bad_params)
        })?;
        let sends: Vec<_> = sent
            .iter()
            .map(|(len, bytes)| {
                let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
                json!({"len": len, "bytes": hex})
            })
            .collect();
        Ok(json!({"sends": sends, "stalled": stalled}))
    }

    /// `usb.phy {vbus?, run?}`: `vbus` sets VBUS present (OTGSC.BSV, off by default); `run` sets or clears USBCMD.RS as a write (a controller started or stopped by something else). The USB controller's PHY events since the last call, oldest first (`{"w": [reg, value]}` a ULPI viewport write, `{"r": [reg, value]}` a read,
    /// `{"rs": 0 | 1}` a change of USBCMD.RS, `{"rst": 1}` a controller reset), and the PHY register file as hex.
    pub(super) fn rpc_usb_phy(&mut self, p: &Params) -> RpcResult {
        if let Some(on) = p.opt_bool("run")? {
            self.with_runtime(|r| {
                r.set_usb_run(on);
                Ok(())
            })?;
        }
        if let Some(present) = p.opt_bool("vbus")? {
            self.with_runtime(|r| {
                r.set_usb_vbus(present);
                Ok(())
            })?;
        }
        let (events, regs) = self.with_runtime(|r| Ok(r.take_usb_phy()))?;
        let events: Vec<Value> = events
            .iter()
            .map(|(kind, a, b)| match *kind {
                "rs" => json!({"rs": a}),
                "rst" => json!({"rst": a}),
                k => json!({ k: [a, b] }),
            })
            .collect();
        let hex: String = regs.iter().map(|b| format!("{b:02x}")).collect();
        Ok(json!({"events": events, "regs": hex}))
    }
}

#[cfg(test)]
mod tests;
