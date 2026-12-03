//! `dev.reload`: the ready state it restores before it writes module code.

use super::*;

/// What the controller knows about the firmware it is running.
/// What a swap leaves behind: the image now running is the baseline with module code written over it, and the boot cache holds the
/// baseline's ready state, not the running image's.
pub(super) struct ReloadState {
    /// SHA-256 of the image running after the last `dev.reload`. The state is valid while `Loaded::current` still is that image.
    running_sha: String,
    /// The image whose ready pair is in the boot cache: the last image that was booted or restored from it.
    baseline: Vec<u8>,
}

/// A `dev.reload` reply with the build report of `build: true` added.
fn with_build(mut reply: Value, build: &Option<Value>) -> Value {
    if let Some(b) = build {
        reply["build"] = b.clone();
    }
    reply
}

/// The modules `dev.reload` swaps without a boot, besides every module that requires `core/ui`.
const SWAP_DEFAULT: &[&str] = &["core/ui", "core/digikit-menu"];

impl Controller {
    /// `dev.reload {modules_dir?, swap_modules?}`: bring the running session to the module objects as they are on disk now, by the
    /// cheapest correct way. The session's module set is the patch record of the running image; the image is made again from the
    /// stock image (the same patchkit apply as `firmware.load {runtime}`, nothing cached) and compared with the image whose ready
    /// state the boot cache holds (the baseline: the running image, or after a swap the one it was swapped from).
    ///
    /// - Only ranges of swap modules differ (`swap_modules`; default `core/ui`, `core/digikit-menu` and every module that requires
    ///   `core/ui`): restore the baseline's cached ready state, write the new bytes of every changed module over it (whole: code,
    ///   data and zeroed bss) and reply `{path: "swap", ranges, bytes, ms, ...}`. This equals a fresh boot of the new image as long
    ///   as nothing in the ready state holds a pointer into the swapped code: the firmware reaches UI code only through the SETTINGS
    ///   hook and the views opened from it, and the ready state is the main screen, SETTINGS never opened. A hook site that changes
    ///   is written too (it is a patch range of its module). The patch record is not compared or written.
    /// - Any other ColdFire range differs, a section other than MAIN or DSP differs, or there is no ready state to restore: load the
    ///   new image (`path: "boot"`, `reason`; a cold boot unless the new image was booted before). A DSP-only difference goes to the
    ///   hot injection of `firmware.load` (`path: "dsp"`).
    /// - Nothing differs: `{path: "none"}`.
    ///
    /// With `build: true` the stale objects of the session's modules are built first, in this process (`runtime_patch::build_modules`):
    /// a `core/*` module's into the module, a content module's into `out/cache/dko`. The reply gets `build: {built: [{id, objects,
    /// ms}], skipped: [id], ms}`. A compiler or assembler error is the error message (nothing is reloaded). SHARC+ objects are built too (Selache
    /// as a library, in this process).
    ///
    /// After a swap the boot cache has no entry for the new image: a plain `firmware.load` of it, or a `restart`, boots cold once.
    pub(super) fn rpc_dev_reload(
        &mut self,
        p: &Params,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        let started = Instant::now();
        let rejected =
            |m: String| RpcError::new(code::FIRMWARE_REJECTED, format!("dev.reload: {m}"));
        if self.job.is_some() || self.patch_job.is_some() {
            return Err(self.busy("dev.reload"));
        }
        let loaded = self.loaded.as_ref().ok_or_else(RpcError::no_firmware)?;
        let current = loaded.current.clone();
        let record = patchkit::verify::patch_record(&current)
            .map_err(|e| rejected(e.to_string()))?
            .ok_or_else(|| rejected("the running image has no patch record (load a patched image or `runtime: true`)".into()))?;
        let root = runtime_patch::find_root(
            p.opt_str("modules_dir")?
                .map(Path::new)
                .or(self.repo_root.as_deref()),
        )
        .map_err(&rejected)?;
        let ids: Vec<String> = record
            .modules
            .iter()
            .map(|t| patchkit::live::owner_id(t).to_string())
            .collect();
        let build = if p.opt_bool("build")?.unwrap_or(false) {
            let sum = runtime_patch::build_modules(&root, &ids).map_err(&rejected)?;
            Some(json!({
                "built": sum.built.iter().map(|b| json!({
                    "id": b.id,
                    "objects": b.objects.iter().map(|o| o.display().to_string()).collect::<Vec<_>>(),
                    "ms": b.ms,
                })).collect::<Vec<_>>(),
                "skipped": sum.skipped,
                "ms": started.elapsed().as_secs_f64() * 1e3,
            }))
        } else {
            None
        };
        let stock = loaded
            .base
            .clone()
            .filter(|b| firmware::sha256_hex(b) == record.base_sha256)
            .or_else(|| runtime_patch::find_stock(&root, &record.base_sha256))
            .ok_or_else(|| {
                rejected(format!(
                    "the stock image {} is not in firmware/",
                    record.base_sha256
                ))
            })?;
        let card = {
            let own = self.auto_card.as_ref().map(|(image, _)| image);
            loaded
                .card
                .as_ref()
                .filter(|c| Some(*c) != own)
                .map(|c| c.display().to_string())
        };
        let stock_main_len = patchkit::firmware::Firmware::parse(&stock)
            .map_err(|e| rejected(e.to_string()))?
            .section(3)
            .map(|s| s.data.len())
            .ok_or_else(|| rejected("the stock image has no MAIN section".into()))?;
        let re = runtime_patch::reapply(&root, &stock, &ids, &["core/ui"]).map_err(&rejected)?;
        let (new_syx, plan) = (re.applied.syx, re.applied.plan);
        let baseline = match &self.reload {
            Some(r) if r.running_sha == firmware::sha256_hex(&current) => r.baseline.clone(),
            _ => current.clone(),
        };
        let diff_of = |from: &[u8]| {
            patchkit::live::diff(from, &new_syx, stock_main_len, &plan)
                .map_err(|e| rejected(e.to_string()))
        };
        // Nothing to do when the running image already is the new one; otherwise the writes are the baseline's difference (a state
        // swapped back to its baseline's bytes is a swap with no ranges).
        let from_current = diff_of(&current)?;
        if from_current.is_empty() {
            let ms = started.elapsed().as_secs_f64() * 1e3;
            return Ok(Some(with_build(
                json!({"path": "none", "ms": ms, "apply_ms": ms}),
                &build,
            )));
        }
        let diff = if baseline == current {
            from_current
        } else {
            diff_of(&baseline)?
        };
        let apply_ms = started.elapsed().as_secs_f64() * 1e3;
        let swap: Vec<String> = match p.get("swap_modules") {
            Some(Value::Array(a)) => a
                .iter()
                .map(|v| {
                    v.as_str()
                        .map(str::to_string)
                        .ok_or_else(|| RpcError::bad_params("swap_modules is a list of module ids"))
                })
                .collect::<Result<_, _>>()?,
            Some(_) => return Err(RpcError::bad_params("swap_modules is a list of module ids")),
            None => SWAP_DEFAULT
                .iter()
                .map(|s| s.to_string())
                .chain(re.requirers)
                .collect(),
        };
        let differing: Vec<&patchkit::live::Change> =
            diff.changes.iter().filter(|c| c.differs).collect();
        let blocker = if !diff.other_sections.is_empty() {
            Some(format!("sections {:?} changed", diff.other_sections))
        } else if let Some(c) = differing.iter().find(|c| !swap.contains(&c.owner)) {
            let who = if c.owner.is_empty() {
                "unowned MAIN bytes"
            } else {
                c.owner.as_str()
            };
            Some(format!("{who} changed at {:#x}", c.addr))
        } else if diff.dsp_changed {
            Some("the DSP section changed".to_string())
        } else {
            None
        };
        // Everything but a swap loads the new image: forced when the ColdFire side differs, a hot DSP injection when it does not.
        let force = !differing.is_empty();
        let load_new = |this: &mut Self, reason: String| {
            let path = if force { "boot" } else { "dsp" };
            let params = json!({
                "bytes": true, "force": force, "start": "auto", "restart": true, "card": card,
                "report_extra": with_build(json!({"path": path, "reason": reason, "apply_ms": apply_ms}), &build),
            });
            this.reload = Some(ReloadState {
                running_sha: firmware::sha256_hex(&new_syx),
                baseline: new_syx.clone(),
            });
            this.firmware_load(&Params(&params), new_syx.clone(), reply)
        };
        if let Some(reason) = blocker {
            return load_new(self, reason);
        }
        // The swap: the baseline's ready state, then the new module bytes.
        let restore_started = Instant::now();
        let restore = json!({"bytes": true, "force": true, "start": "snapshot", "restart": true, "card": card});
        let restored = match self.firmware_load(&Params(&restore), baseline.clone(), reply) {
            Ok(Some(report)) => report,
            Ok(None) => {
                return Err(rejected(
                    "internal: restoring a ready state started a boot".into(),
                ));
            }
            Err(e) => return load_new(self, format!("no ready state to restore: {}", e.message)),
        };
        let restore_ms = restore_started.elapsed().as_secs_f64() * 1e3;
        let write_started = Instant::now();
        let mut bytes = 0;
        for c in &diff.changes {
            let addr = u32::try_from(c.addr)
                .map_err(|_| rejected(format!("{:#x} is not a 32-bit address", c.addr)))?;
            self.with_runtime(|r| r.write_ram(addr, &c.bytes).map_err(RpcError::bad_params))?;
            bytes += c.bytes.len();
        }
        let write_ms = write_started.elapsed().as_secs_f64() * 1e3;
        let analysis = Analysis::of(&new_syx).map_err(&rejected)?;
        if let Some(l) = self.loaded.as_mut() {
            l.runtime_info = patch_runtime_info(&new_syx);
            l.current = new_syx.clone();
            l.current_analysis = Some(analysis);
        }
        self.reload = Some(ReloadState {
            running_sha: firmware::sha256_hex(&new_syx),
            baseline,
        });
        Ok(Some(with_build(
            json!({
                "path": "swap", "ranges": diff.changes.len(), "bytes": bytes, "owners": diff.owners(),
                "ms": started.elapsed().as_secs_f64() * 1e3, "apply_ms": apply_ms, "restore_ms": restore_ms, "write_ms": write_ms,
                "restore": restored["start_used"],
            }),
            &build,
        )))
    }
}
