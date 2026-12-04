//! Boot and soft reset: the instruction bound of a boot.

use super::*;

/// Most guest instructions a cold boot may take before it is called stuck.
pub(super) const BOOT_LIMIT: u64 = 3_000_000_000;

impl Controller {
    /// The RAM range the device model keeps across a soft reset: `(base, bytes)` from the device file (`[digikit] keep_base`, `keep_bytes`).
    fn keep_ram_range(&mut self) -> Option<(u32, u32)> {
        let diag = self.engine.runtime.as_mut()?.diagnostics();
        let device = diag["device"].as_str()?;
        plusdrive_format::device_profile::Registry::load()
            .ok()?
            .keep_ram(device)
    }

    /// The guest asked for a soft reset (RCM.RCR): boot the same patched firmware again from the reset entry, on the card as the
    /// guest left it (its writes laid over the image), with coupled DSP audio when available.
    // split: phase 2
    pub(super) fn soft_reset(&mut self) {
        // The guest rewrote the flash container (the OS upgrade): the bootstrap boots what it wrote, so the emulator does too.
        let installed_flash = self.engine.flash_boot.take();
        let mut flash_boot = self
            .engine
            .job
            .as_mut()
            .and_then(|job| job.flash_boot.take())
            .or(installed_flash);
        let mut flashed_image = None;
        if let (Some(runtime), Some(loaded)) = (&self.engine.runtime, &self.engine.loaded) {
            let writes = runtime.flash_writes();
            if writes.erases > 0 || writes.programs > 0 {
                flash_boot = None;
            }
            if writes.programs > 0
                && let Some(flash) = runtime.flash_bytes(0x80000, 0x300000)
            {
                match FlashBoot::read(flash, &loaded.current, self.engine.epoch) {
                    Ok((image, boot)) => {
                        self.emit(EngineEvent::FlashBooted {
                            sha256: boot.syx_sha256.clone(),
                        });
                        flashed_image = Some(image);
                        flash_boot = Some(boot);
                    }
                    Err(e) => self.emit(EngineEvent::FlashInvalid {
                        reason: e.to_string(),
                    }),
                }
            }
        }
        // A firmware given on the command line is loaded as stock, without an analysis: make it here.
        let analysed = match self.engine.loaded.as_mut() {
            Some(loaded) => loaded.find_base().and_then(|()| {
                if let Some(image) = &flashed_image {
                    return Analysis::of(image);
                }
                loaded.ensure_analysis()?;
                Ok(loaded
                    .current_analysis
                    .clone()
                    .expect("ensure_analysis made it"))
            }),
            None => Err("no firmware loaded".into()),
        };
        let new = match analysed {
            Ok(new) => new,
            Err(reason) => {
                self.reset_overlay = None;
                self.engine.reset_ram = None;
                self.emit(EngineEvent::CpuReset(CpuReset::Unsupported {
                    reason,
                    count: None,
                }));
                self.finish_job(Err(RpcError::new(
                    code::GUEST_FAULT,
                    "boot loop: the restart failed",
                )));
                self.engine.mode = Mode::Paused;
                return;
            }
        };
        let loaded = self.engine.loaded.as_ref().expect("checked above");
        let same_image = flashed_image.is_none();
        let runtime_info = same_image.then(|| loaded.runtime_info.clone()).flatten();
        let (bytes, card, base_sha, base_bytes) = (
            flashed_image.unwrap_or_else(|| loaded.current.clone()),
            loaded.card.clone(),
            loaded.base_sha.clone(),
            loaded.base.clone(),
        );
        self.reset_overlay = self.engine.runtime.as_ref().map(|r| r.card_overlay());
        self.engine.reset_ram = self.keep_ram_range().and_then(|(base, bytes)| {
            self.engine
                .runtime
                .as_mut()
                .map(|r| r.peek_ram(base, bytes))
        });
        let (tx, _rx) = mpsc::channel();
        // A reset during boot continues the original load request, as the coupled worker does.
        let boot = self.engine.job.take();
        let boot_reply = boot
            .as_ref()
            .and_then(|job| self.replies.remove(&job.ticket));
        let reply = boot_reply.as_ref().unwrap_or(&tx);
        let mut report = boot
            .as_ref()
            .map_or_else(|| json!({}), |job| job.partial.clone());
        if let Some(fields) = report.as_object_mut() {
            fields.remove("runtime");
        }
        if let Some(runtime) = runtime_info {
            report["runtime"] = runtime;
        }
        match self.load_patched(
            bytes,
            card,
            new,
            base_sha,
            base_bytes,
            &mut report,
            "cold",
            None,
            reply,
        ) {
            Ok(true) => {
                // A coupled worker preserves the caller's mode. A ColdFire boot job resumes free running.
                if let Some(job) = &mut self.patch_job {
                    job.flash_boot = flash_boot;
                } else if let Some(job) = &mut self.engine.job {
                    job.flash_boot = flash_boot;
                    self.engine.mode = Mode::Free;
                }
                self.emit(EngineEvent::CpuReset(CpuReset::ColdBootStarted));
            }
            Ok(false) => {
                self.reset_overlay = None;
                self.engine.reset_ram = None;
                self.engine.mode = Mode::Paused;
                let reason = "the boot was installed without a worker";
                self.emit(EngineEvent::CpuReset(CpuReset::Unsupported {
                    reason: reason.into(),
                    count: None,
                }));
                let _ = reply.send(Err(RpcError::new(code::GUEST_FAULT, reason)));
            }
            Err(e) => {
                self.reset_overlay = None;
                self.engine.reset_ram = None;
                self.emit(EngineEvent::CpuReset(CpuReset::Unsupported {
                    reason: e.message.clone(),
                    count: None,
                }));
                self.engine.mode = Mode::Paused;
                let _ = reply.send(Err(e));
            }
        }
    }

    /// Finish an old-runtime target, or continue a cold boot with the coupled path's reset bound.
    // split: phase 2
    pub(super) fn handle_reset(&mut self) {
        if !self.engine.reset_pending {
            return;
        }
        if matches!(
            self.engine.job.as_ref().map(|j| &j.kind),
            Some(JobKind::Boot { .. })
        ) {
            self.engine.boot_resets += 1;
            self.engine.reset_pending = false;
            if self.engine.boot_resets > 8 {
                self.finish_job(Err(RpcError::new(
                    code::GUEST_FAULT,
                    "boot loop: the restart failed",
                )));
                self.engine.mode = Mode::Paused;
                self.emit(EngineEvent::CpuReset(CpuReset::Unsupported {
                    reason: "boot loop".into(),
                    count: Some(self.engine.boot_resets),
                }));
            } else {
                self.emit(EngineEvent::CpuReset(CpuReset::DuringBoot {
                    count: self.engine.boot_resets,
                }));
                self.soft_reset();
            }
        } else {
            // Targets belong to the old runtime. Do not keep stepping it after RCM.RCR.
            self.finish_job(Ok(json!({"runtime_replaced": true})));
        }
    }
}

#[cfg(test)]
mod tests;
