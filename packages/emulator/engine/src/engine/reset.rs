//! A guest reset (RCM.RCR): the image it boots again, the state it carries over and the bound on resets before ready.

use super::*;

mod restart;

pub use restart::SoftResetOutcome;

/// Most guest resets in a row before the boot is called a loop.
const BOOT_RESET_LIMIT: u32 = 8;

/// What the plumbing needs to boot the same patched firmware again after a guest reset.
pub struct SoftReset {
    pub bytes: Vec<u8>,
    pub card: Option<PathBuf>,
    pub new: Analysis,
    pub base_sha: String,
    pub base_bytes: Option<Vec<u8>>,
    /// The keys held since power-on in the boot this reset interrupts: they are still down in the next one.
    pub initial_buttons: InitialButtons,
    /// The report to continue: that of the boot this reset interrupts, else empty.
    pub report: Value,
    /// The flash the guest wrote, to publish when the boot reaches ready.
    pub flash_boot: Option<FlashBoot>,
    /// The boot job this reset ends: the request it belongs to continues with the new boot.
    pub continues: Option<Ticket>,
}

/// What the run loop does about a reset the guest asked for.
pub enum ResetStep {
    /// No reset is pending.
    Idle,
    /// The running job's targets belong to the old runtime: end it.
    EndJob,
    /// The boot loop bound is exceeded: end the job and stop.
    GiveUp { count: u32 },
    /// Boot again.
    Reboot,
}

impl Engine {
    /// The RAM range the device model keeps across a soft reset: `(base, bytes)` from the device file (`[digikit] keep_base`, `keep_bytes`).
    fn keep_ram_range(&mut self) -> Option<(u32, u32)> {
        let diag = self.runtime.as_mut()?.diagnostics();
        let device = diag["device"].as_str()?;
        plusdrive_format::device_profile::Registry::load()
            .ok()?
            .keep_ram(device)
    }

    /// The guest asked for a soft reset (RCM.RCR): take what the boot again needs from the runtime: the card as the guest left it
    /// (its writes laid over the image) and the kept RAM. An image the guest flashed is booted instead of the loaded one. An `Err` is
    /// why there is no restart.
    pub fn begin_soft_reset(&mut self) -> Result<SoftReset, String> {
        // The guest rewrote the flash container (the OS upgrade): the bootstrap boots what it wrote, so the emulator does too.
        let installed_flash = self.flash_boot.take();
        let mut flash_boot = self
            .job
            .as_mut()
            .and_then(|job| job.flash_boot.take())
            .or(installed_flash);
        let mut flashed_image = None;
        if let (Some(runtime), Some(loaded)) = (&self.runtime, &self.loaded) {
            let writes = runtime.flash_writes();
            if writes.erases > 0 || writes.programs > 0 {
                flash_boot = None;
            }
            if writes.programs > 0
                && let Some(flash) = runtime.flash_bytes(0x80000, 0x300000)
            {
                match FlashBoot::read(flash, &loaded.current, self.epoch) {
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
        let analysed = match self.loaded.as_mut() {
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
                self.reset_ram = None;
                self.emit(EngineEvent::CpuReset(CpuReset::Unsupported {
                    reason: reason.clone(),
                    count: None,
                }));
                return Err(reason);
            }
        };
        let loaded = self.loaded.as_ref().expect("checked above");
        let same_image = flashed_image.is_none();
        let runtime_info = same_image.then(|| loaded.runtime_info.clone()).flatten();
        let (bytes, card, base_sha, base_bytes) = (
            flashed_image.unwrap_or_else(|| loaded.current.to_vec()),
            loaded.card.clone(),
            loaded.base_sha.clone(),
            loaded.base.clone(),
        );
        self.reset_overlay = self.runtime.as_ref().map(|r| r.card_overlay());
        self.reset_ram = self
            .keep_ram_range()
            .and_then(|(base, bytes)| self.runtime.as_mut().map(|r| r.peek_ram(base, bytes)));
        // A reset during boot continues the original load request, as the coupled worker does.
        let boot = self.job.take();
        self.want_auto_no(boot.is_some() && self.auto_no);
        let mut report = boot
            .as_ref()
            .map_or_else(|| json!({}), |job| job.partial.clone());
        if let Some(fields) = report.as_object_mut() {
            fields.remove("runtime");
        }
        if let Some(runtime) = runtime_info {
            report["runtime"] = runtime;
        }
        let initial_buttons = match boot.as_ref().map(|job| &job.kind) {
            Some(JobKind::Boot {
                initial_buttons, ..
            }) => initial_buttons.clone(),
            _ => Vec::new(),
        };
        Ok(SoftReset {
            initial_buttons,
            bytes,
            card,
            new,
            base_sha,
            base_bytes,
            report,
            flash_boot,
            continues: boot.map(|job| job.ticket),
        })
    }

    /// The boot again started: the guest's flash is published when it reaches ready, and a ColdFire boot job resumes free running
    /// (a coupled worker preserves the caller's mode).
    pub fn reset_boot_started(&mut self, flash_boot: Option<FlashBoot>) {
        if let Some(boot) = self.patch.as_mut() {
            boot.flash_boot = flash_boot;
        } else if let Some(job) = &mut self.job {
            job.flash_boot = flash_boot;
            self.mode = Mode::Free;
        }
        self.emit(EngineEvent::CpuReset(CpuReset::ColdBootStarted));
    }

    /// The boot again did not start: nothing carries over to a later load, and the run stops.
    pub fn reset_failed(&mut self, reason: &str) {
        self.reset_overlay = None;
        self.reset_ram = None;
        self.mode = Mode::Paused;
        self.emit(EngineEvent::CpuReset(CpuReset::Unsupported {
            reason: reason.into(),
            count: None,
        }));
    }

    /// The run stops after a reset the plumbing ended the job for.
    pub fn pause(&mut self) {
        self.mode = Mode::Paused;
    }

    /// What to do about a pending reset: a boot job counts it against the bound, any other job has targets on the old runtime.
    pub fn reset_step(&mut self) -> ResetStep {
        if !self.reset_pending {
            return ResetStep::Idle;
        }
        if !matches!(
            self.job.as_ref().map(|j| &j.kind),
            Some(JobKind::Boot { .. })
        ) {
            return ResetStep::EndJob;
        }
        self.boot_resets += 1;
        self.reset_pending = false;
        if self.boot_resets > BOOT_RESET_LIMIT {
            return ResetStep::GiveUp {
                count: self.boot_resets,
            };
        }
        self.emit(EngineEvent::CpuReset(CpuReset::DuringBoot {
            count: self.boot_resets,
        }));
        ResetStep::Reboot
    }

    /// The boot loop bound is exceeded: the run stops.
    pub fn give_up_reset(&mut self, count: u32) {
        self.mode = Mode::Paused;
        self.emit(EngineEvent::CpuReset(CpuReset::Unsupported {
            reason: "boot loop".into(),
            count: Some(count),
        }));
    }
}
