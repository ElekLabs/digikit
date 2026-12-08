//! MIDI and USB: bytes in and out, bulk transfers and the control and PHY state.

use super::*;

/// What `usb_ctrl` sent on the data endpoint: each entry's length and bytes.
pub type UsbSends = Vec<(u32, Vec<u8>)>;

/// What `usb_phy` reports: the PHY state changes (name, old, new) and the bytes the PHY queued.
pub type UsbPhyState = (Vec<(&'static str, u8, u8)>, Vec<u8>);

impl Engine {
    /// Whether `epoch` is not the runtime's (the request was made for one that has been replaced).
    pub fn is_stale_epoch(&self, epoch: u64) -> bool {
        epoch != self.epoch
    }

    /// Whether the guest is busy with a soft reset or a stepping job (USB MIDI is refused meanwhile).
    pub fn resetting_or_running(&self) -> bool {
        self.reset_pending || self.job.is_some()
    }

    /// Queue bytes on the MIDI DIN input (UART9), one per `period` instructions; how many were queued.
    pub fn midi_in(&mut self, data: &[u8], period: u64) -> EngineResult<usize> {
        self.with_runtime(|r| r.midi_in(data, period).map_err(EngineError::bad_params))
    }

    /// Hand bytes to the firmware's USB MIDI receive callback in calls of `chunk` bytes `period` instructions apart.
    pub fn usb_midi_in(
        &mut self,
        data: &[u8],
        chunk: Option<usize>,
        period: Option<u64>,
    ) -> EngineResult<usize> {
        self.with_runtime(|r| {
            r.usb_midi_in_paced(data, chunk, period)
                .map_err(EngineError::bad_params)
        })
    }

    /// Take the bytes the firmware sent on MIDI DIN (or, with `usb`, to the USB MIDI transmit function) since the last call, and the
    /// MIDI status. The first USB call starts the USB capture.
    pub fn midi_out(&mut self, usb: bool) -> EngineResult<(Vec<u8>, Value)> {
        self.with_runtime(|r| {
            if usb {
                r.usb_midi_watch().map_err(EngineError::bad_params)?;
            }
            let bytes = if usb {
                r.take_usb_out()
            } else {
                r.take_midi_out()
            };
            Ok((bytes, json!(r.midi_status())))
        })
    }

    /// A host message on the vendor bulk endpoint, through the dTDs the guest has queued.
    pub fn bulk_in(
        &mut self,
        data: &[u8],
        period: Option<u64>,
        connect: Option<u32>,
        zlp: Option<bool>,
    ) -> EngineResult<usize> {
        self.with_runtime(|r| {
            r.usb_bulk_in(data, period, connect, zlp)
                .map_err(EngineError::bad_params)
        })
    }

    /// Take what the guest queued on EP2 IN since the last call, and the MIDI status. The first call starts the capture.
    pub fn bulk_out(&mut self) -> EngineResult<(Vec<u8>, Value)> {
        self.with_runtime(|r| {
            r.usb_bulk_watch().map_err(EngineError::bad_params)?;
            Ok((r.take_bulk_out(), json!(r.midi_status())))
        })
    }

    /// One control request to the firmware's EP0 handling: run until the setup handler `call` has returned.
    pub fn usb_ctrl(
        &mut self,
        setup: [u8; 8],
        setup_addr: u32,
        call: u32,
        send: u32,
    ) -> EngineResult<(UsbSends, bool)> {
        self.with_runtime(|r| {
            r.usb_ctrl(setup, setup_addr, call, send)
                .map_err(EngineError::bad_params)
        })
    }

    /// Set VBUS and the run bit as asked, then take the PHY events since the last call and the PHY register file.
    pub fn usb_phy(&mut self, run: Option<bool>, vbus: Option<bool>) -> EngineResult<UsbPhyState> {
        if let Some(on) = run {
            self.with_runtime(|r| {
                r.set_usb_run(on);
                Ok(())
            })?;
        }
        if let Some(present) = vbus {
            self.with_runtime(|r| {
                r.set_usb_vbus(present);
                Ok(())
            })?;
        }
        self.with_runtime(|r| Ok(r.take_usb_phy()))
    }
}
