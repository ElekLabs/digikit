//! A coupled cold boot's worker has reported: install the ready pair, boot again after a guest reset, or fail the request it answers.

use std::sync::mpsc::TryRecvError;

use super::*;
use crate::pair_dir::discard_pair;

#[cfg(feature = "sharc")]
use super::super::load::CoupledLoad;

/// What polling the worker found.
pub enum PatchPoll {
    /// The worker has not reported (or none runs).
    Nothing,
    /// A new boot took over the request: the reply that waited for `from` now waits for `to`.
    Continued { from: Ticket, to: Ticket },
    /// The boot ended: answer the request that waited for `ticket`; `job_done` answers a stepping job the install ended.
    Finished {
        ticket: Ticket,
        result: EngineResult<Value>,
        job_done: Option<JobDone>,
    },
}

impl Engine {
    /// Install the finished coupled cold boot, or report why not.
    pub fn poll_patch(&mut self, host: &mut dyn LoadHost) -> PatchPoll {
        let Some(boot) = self.patch.as_ref() else {
            return PatchPoll::Nothing;
        };
        let outcome = match boot.done.as_ref().map(|done| done.try_recv()) {
            Some(Ok(outcome)) => outcome,
            Some(Err(TryRecvError::Empty)) | None => return PatchPoll::Nothing,
            Some(Err(TryRecvError::Disconnected)) => Err("boot worker stopped".into()),
        };
        let Some((ended, next)) = self.end_patch_boot(outcome) else {
            return PatchPoll::Nothing;
        };
        let ticket = ended.ticket;
        let mut flash_boot = ended.flash_boot;
        let failed = |error: EngineError| PatchPoll::Finished {
            ticket,
            result: Err(error),
            job_done: None,
        };
        let result = match next {
            PatchNext::Reboot(install) => {
                let PatchInstall {
                    initial_buttons,
                    bytes,
                    card,
                    new,
                    base_sha,
                    base_bytes,
                    mut report,
                    ..
                } = install;
                match self.load_patched_coupled(
                    host,
                    &bytes,
                    &card,
                    &new,
                    &base_sha,
                    &base_bytes,
                    &mut report,
                    Start::Cold,
                    initial_buttons.as_deref(),
                    None,
                ) {
                    #[cfg(feature = "sharc")]
                    Ok(CoupledLoad::Started(to)) => {
                        self.carry_flash_boot(flash_boot);
                        return PatchPoll::Continued { from: ticket, to };
                    }
                    _ => {
                        return failed(EngineError::guest_fault("boot loop: the restart failed"));
                    }
                }
            }
            PatchNext::Failed(error) => Err(error),
            PatchNext::Install { install, waited } => {
                if waited.is_some()
                    && let Some(pair) = install.audio.snapshot.parent()
                {
                    // Another process booted this entry; this load restores it, as a cache hit.
                    self.store.used(pair);
                }
                // The waited-for pair is unusable (gone, evicted, torn): boot cold, as a bad cache hit does.
                let again = waited.map(|_| {
                    (
                        install.initial_buttons.clone(),
                        install.bytes.clone(),
                        install.card.clone(),
                        install.new.clone(),
                        install.base_sha.clone(),
                        install.base_bytes.clone(),
                        install.report.clone(),
                        install.audio.snapshot.parent().map(Path::to_path_buf),
                    )
                });
                let synced = Self::card_synced(host, install.card.as_deref());
                let installed = self.install_patched_audio(install, synced);
                self.settle_load(host);
                match (installed, again) {
                    (
                        Err(e),
                        Some((buttons, bytes, card, new, base_sha, base_bytes, mut report, pair)),
                    ) => {
                        report["cache_note"] =
                            format!("waited-for pair unusable: {}", e.message).into();
                        if let Some(pair) = pair {
                            discard_pair(&pair);
                        }
                        match self.load_patched_coupled(
                            host,
                            &bytes,
                            &card,
                            &new,
                            &base_sha,
                            &base_bytes,
                            &mut report,
                            Start::Cold,
                            buttons.as_deref(),
                            None,
                        ) {
                            #[cfg(feature = "sharc")]
                            Ok(CoupledLoad::Started(to)) => {
                                self.carry_flash_boot(flash_boot);
                                return PatchPoll::Continued { from: ticket, to };
                            }
                            Ok(_) => Err(EngineError::guest_fault(
                                "the cold boot after an unusable waited-for pair did not start",
                            )),
                            Err(e) => Err(e),
                        }
                    }
                    (done, _) => done,
                }
            }
        };
        let installed = result.is_ok();
        if installed {
            self.install_flash_boot(flash_boot.take());
        }
        let cancelled = matches!(&result, Err(e) if e.kind == ErrorKind::Cancelled);
        self.emit(EngineEvent::FirmwareBootLoaded {
            ok: result.is_ok(),
            seconds: ended.seconds,
            cancelled,
            error: result.as_ref().err().map(|e| e.message.clone()),
            dsp_start_seconds: result
                .as_ref()
                .ok()
                .and_then(|report| report["boot"]["dsp_start_seconds"].as_f64()),
            dsp_start_reused: result
                .as_ref()
                .is_ok_and(|report| report["boot"]["dsp_start_reused"] == true),
        });
        let result = result.map(|mut report| {
            report["seconds"] = ended.seconds.into();
            report
        });
        // The old runtime kept stepping while the boot ran on its worker: a step or run-until job in flight ends at the install.
        let job_done = if installed && self.stepping_job_in_flight() {
            self.finish_job(Ok(json!({"runtime_replaced": true})))
        } else {
            None
        };
        PatchPoll::Finished {
            ticket,
            result,
            job_done,
        }
    }
}
