//! Saving and loading the machine state, and the digest of it.

use super::*;

impl Controller {
    /// Whether the card `image` comes from a synced card folder: the loaded one, the startup `--card-folder` the first card load will
    /// adopt, or a device folder card (`adopt_card_folder`).
    /// The directory of the booted-state snapshots (see `Config::run_dir`).
    pub(super) fn snapshot_root(&self) -> PathBuf {
        self.snapshot_dir.clone().unwrap_or_else(|| {
            std::env::var_os("DIGI_SNAPSHOT_DIR")
                .map_or_else(|| self.run_dir.join("patched"), PathBuf::from)
        })
    }

    /// `state.save {path}`: the ColdFire state (registers, RAM, peripherals, the card's write overlay)
    /// as a snapshot file, written whole (`.part`, then renamed). The scenario clock restarts here
    /// (`rebase_clock`), as after a cold boot that reached ready, so a run that goes on after the save
    /// and one that restores it count `elapsed` the same way.
    pub(super) fn rpc_state_save(&mut self, p: &Params) -> RpcResult {
        let path = PathBuf::from(p.str("path")?);
        if self.engine.job.is_some() {
            return Err(self.busy("saving"));
        }
        let data = self.engine.save_state()?;
        write_snapshot(&path, &data)?;
        self.engine.rebase_clock();
        let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
        Ok(json!({"path": path.display().to_string(), "bytes": bytes}))
    }

    /// `state.load {path}`: restore a `state.save` snapshot into the runtime a `firmware.load` just
    /// installed (not stepped yet; the same MAIN and the same card, which the snapshot checks by
    /// digest and capacity). A fresh state after a reset is `firmware.load` then `state.load`, about
    /// 0.3 s instead of a cold boot.
    pub(super) fn rpc_state_load(&mut self, p: &Params) -> RpcResult {
        let path = PathBuf::from(p.str("path")?);
        if self.engine.job.is_some() {
            return Err(self.busy("loading"));
        }
        let runtime = self
            .engine
            .runtime
            .as_mut()
            .ok_or_else(RpcError::no_firmware)?;
        if runtime.icount() != 0 {
            return Err(RpcError::new(
                code::BAD_PARAMS,
                "state.load needs a runtime that has not run: firmware.load first",
            ));
        }
        let data =
            std::fs::read(&path).map_err(|e| RpcError::io(format!("{}: {e}", path.display())))?;
        runtime.restore_state(&data).map_err(|e| {
            RpcError::new(code::FIRMWARE_REJECTED, format!("{}: {e}", path.display()))
        })?;
        runtime.resume_watch();
        self.engine.flash_boot = None;
        self.engine.held.clear();
        self.engine.epoch += 1;
        Ok(
            json!({"path": path.display().to_string(), "bytes": data.len(), "icount": runtime.icount()}),
        )
    }

    /// `state.digest {arch?}`: the digest of the saved state. `arch: true` leaves out the counters of how the instructions were run
    /// (interpreted, idle skipped, RAM clear skipped), so runs that reach the same guest state by different paths have the same digest.
    pub(super) fn rpc_state_digest(&mut self, p: &Params) -> RpcResult {
        let arch = p.opt_bool("arch")?.unwrap_or(false);
        self.with_runtime(|r| {
            if arch {
                r.state_digest_arch()
            } else {
                r.state_digest()
            }
            .map(|digest| json!({"digest": digest}))
            .map_err(|e| RpcError::new(code::GUEST_FAULT, e))
        })
    }
}
