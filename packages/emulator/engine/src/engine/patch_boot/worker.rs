//! The coupled cold boot's worker thread: it claims the entry's boot lock, boots to ready into the staging directory and publishes the
//! pair with one rename.

use std::{sync::mpsc, thread};

use super::*;
use crate::pair_dir::publish_pair;

impl Engine {
    /// Start the coupled cold boot on its worker thread; the ticket the request is answered under. One process boots an entry at a
    /// time: another waits for it and restores it (`PairStore::claim_boot`). The worker's outcome is taken by `poll_patch`.
    pub(in crate::engine) fn spawn_patch_boot(
        &mut self,
        plan: CoupledBoot,
        pair: PathBuf,
    ) -> EngineResult<Ticket> {
        let (ticket, boot) = self.start_patch_boot(plan);
        let (done_tx, done) = mpsc::channel();
        let (worker_cancel, worker_tmp, worker_pair) =
            (boot.cancel_flag(), boot.staging().to_path_buf(), pair);
        let forced_fresh = boot.forced_fresh();
        let store = self.store.clone();
        let spawned = thread::Builder::new()
            .name("digi-patched-boot".into())
            .spawn(move || {
                let claim = store.claim_boot(
                    forced_fresh,
                    &worker_pair,
                    &|| worker_pair.join("digi-audio-m5.snap").is_file(),
                    &worker_cancel,
                    &|advance| boot.waiting_for_holder(advance),
                );
                boot.claim_ended();
                let (boot_lock, restored_after) = match claim {
                    BootClaim::Boot(lock) => (Some(lock), None),
                    BootClaim::Ready { waited } => (None, Some(waited.as_secs_f64())),
                    BootClaim::Unlocked { waited } => {
                        if !waited.is_zero() {
                            eprintln!(
                                "snapshot: waited {:.1} s for another process's boot of {}; booting anyway",
                                waited.as_secs_f64(),
                                worker_pair.display()
                            );
                        }
                        (None, None)
                    }
                };
                if let Some(waited) = restored_after {
                    eprintln!(
                        "snapshot: waited {waited:.1} s for another process's boot of {}",
                        worker_pair.display()
                    );
                    let _ = done_tx.send(Ok(PatchBooted {
                        icount: 0,
                        frames: 0,
                        wall_seconds: 0.0,
                        dsp_start_seconds: 0.0,
                        dsp_start_reused: false,
                        waited_seconds: Some(waited),
                    }));
                    return;
                }
                let result = match boot.run(&|| {
                    if let Some(lock) = &boot_lock {
                        lock.progress();
                    }
                }) {
                    // The boot's own result is reported even when another boot published the same pair first.
                    Ok(booted) => publish_pair(&worker_tmp, &worker_pair)
                        .map(|_| {
                            store.evict_except(&worker_pair);
                            booted
                        })
                        .map_err(|e| format!("publish {}: {e}", worker_pair.display())),
                    Err(e) => {
                        let _ = std::fs::remove_dir_all(&worker_tmp);
                        Err(e)
                    }
                };
                let _ = done_tx.send(result);
            });
        if let Err(e) = spawned {
            self.drop_patch();
            return Err(EngineError::io(format!("boot thread: {e}")));
        }
        if let Some(boot) = self.patch.as_mut() {
            boot.done = Some(done);
        }
        Ok(ticket)
    }
}
