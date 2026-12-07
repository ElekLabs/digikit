//! A patched main booted on a worker thread: what the plumbing does when the worker has reported.

use super::*;

/// What `load_patched_coupled` did.
pub(super) enum CoupledLoad {
    /// Installed now (a cached ready pair).
    #[cfg(feature = "sharc")]
    Done,
    /// A worker is cold booting; the reply comes when it is ready.
    #[cfg(feature = "sharc")]
    Started,
    /// No coupled inputs for this base; the ColdFire-only path takes over.
    Unavailable(String),
}

impl Controller {
    /// Install the finished coupled cold boot, or report why not.
    pub(super) fn poll_patch(&mut self) {
        let Some(done) = self.patch_done.as_ref() else {
            return;
        };
        let outcome = match done.try_recv() {
            Ok(outcome) => outcome,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err("boot worker stopped".into()),
        };
        self.patch_done = None;
        let Some((ended, next)) = self.engine.end_patch_boot(outcome) else {
            return;
        };
        let (silent, _answers) = mpsc::channel();
        let reply = self.replies.remove(&ended.ticket).unwrap_or(silent);
        let mut flash_boot = ended.flash_boot;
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
                    &bytes,
                    &card,
                    &new,
                    &base_sha,
                    &base_bytes,
                    &mut report,
                    Start::Cold,
                    initial_buttons.as_deref(),
                    &reply,
                ) {
                    #[cfg(feature = "sharc")]
                    Ok(CoupledLoad::Started) => {
                        self.engine.carry_flash_boot(flash_boot);
                        return;
                    }
                    _ => {
                        let _ = reply.send(Err(RpcError::new(
                            code::GUEST_FAULT,
                            "boot loop: the restart failed",
                        )));
                        return;
                    }
                }
            }
            PatchNext::Failed(error) => Err(RpcError::from(error)),
            PatchNext::Install { install, waited } => {
                if waited.is_some()
                    && let Some(pair) = install.audio.snapshot.parent()
                {
                    // Another process booted this entry; this load restores it, as a cache hit.
                    SnapshotStore::used(pair);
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
                let synced = self.card_synced(install.card.as_deref());
                let installed = self.engine.install_patched_audio(install, synced);
                self.settle_load();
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
                            &bytes,
                            &card,
                            &new,
                            &base_sha,
                            &base_bytes,
                            &mut report,
                            Start::Cold,
                            buttons.as_deref(),
                            &reply,
                        ) {
                            #[cfg(feature = "sharc")]
                            Ok(CoupledLoad::Started) => {
                                self.engine.carry_flash_boot(flash_boot);
                                return;
                            }
                            Ok(_) => Err(RpcError::new(
                                code::GUEST_FAULT,
                                "the cold boot after an unusable waited-for pair did not start",
                            )),
                            Err(e) => Err(e),
                        }
                    }
                    (done, _) => done.map_err(RpcError::from),
                }
            }
        };
        let installed = result.is_ok();
        if installed {
            self.engine.install_flash_boot(flash_boot.take());
        }
        let cancelled = matches!(&result, Err(e) if e.code == code::CANCELLED);
        self.emit(EngineEvent::FirmwareBootLoaded {
            ok: result.is_ok(),
            seconds: ended.seconds,
            cancelled,
            error: result.as_ref().err().map(|e| e.message.clone()),
        });
        let _ = reply.send(result.map(|mut report| {
            report["seconds"] = ended.seconds.into();
            self.envelope(report)
        }));
        // The old runtime kept stepping while the boot ran on its worker: a step or run-until job in flight ends at the install.
        if installed && self.engine.stepping_job_in_flight() {
            self.finish_job(Ok(json!({"runtime_replaced": true})));
        }
    }
}
