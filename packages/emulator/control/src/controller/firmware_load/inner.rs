//! The body of a firmware load: the checks, the load kinds and the report.

use super::*;

impl Controller {
    pub(super) fn firmware_load_inner(
        &mut self,
        p: &Params,
        mut bytes: Vec<u8>,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        let rejected = |m: String| RpcError::new(code::FIRMWARE_REJECTED, m);
        if self.engine.job.is_some() || self.patch_job.is_some() {
            return Err(self.busy("loading firmware"));
        }
        if bytes.len() > MAX_SYX {
            return Err(rejected("firmware image exceeds 32 MiB".into()));
        }
        // What the running firmware wrote (a pending debounce) goes to its own device's folder before the next load switches the
        // mirror to the folder of the device it loads.
        self.mirror_flush();
        self.folder_state.clear_next_auto();
        let started = Instant::now();
        let start = p.opt_str("start")?.unwrap_or("auto");
        if !matches!(start, "auto" | "snapshot" | "cold") {
            return Err(RpcError::bad_params("start is auto, snapshot or cold"));
        }
        let initial_buttons = parse_initial_buttons(p.get("initial_buttons"))?;
        let force = p.opt_bool("force")?.unwrap_or(false);
        self.engine.want_auto_no = p.opt_bool("auto_no")?.unwrap_or(false);
        let mut base_param = p.opt_str("base_sha256")?.map(str::to_ascii_lowercase);
        // `runtime`: patch the stock image with the device's patch set here (cached); a patched input is left as it is.
        let runtime_requested = p.opt_bool("runtime")?.unwrap_or(false);
        let patch_set = p.opt_str("patch_set")?;
        if patch_set.is_some() && !runtime_requested {
            return Err(RpcError::bad_params("patch_set needs runtime: true"));
        }
        // `replace`: load as the first firmware (nothing of the running one is reused, and a different device is fine): the webview's
        // Open and Reload. Without it the image is a variant of the running one (injection).
        let replace = p.opt_bool("replace")?.unwrap_or(false);
        let restart = p.opt_bool("restart")?.unwrap_or(false);
        // The image's device decides which of the caller's preferences apply (the UI sends its own unconditionally).
        let offers = LoadOffers::of(&bytes);
        let mut dsp_note = None;
        // `dsp`: the DSP choice of this load and the loads after it (true when the controller started without `--no-dsp`).
        if let Some(dsp) = p.opt_bool("dsp")? {
            if !offers.dsp_choice {
                dsp_note = Some(json!({
                    "requested": dsp, "in_force": self.engine.dsp, "applied": false,
                    "reason": "device has no DSP choice",
                }));
            } else if dsp != self.engine.dsp && !replace {
                return Err(RpcError::bad_params(
                    "dsp changes with replace: true (a load that starts the firmware over)",
                ));
            } else {
                self.engine.dsp = dsp;
            }
        }
        let mut stock_base: Option<Vec<u8>> = None;
        let mut runtime_report = None;
        let runtime_requested = if runtime_requested && !offers.runtime {
            runtime_report = Some(json!({
                "patched": false,
                "skipped": "device has no digikit runtime",
                "reason": "runtime: skipped (device has no digikit runtime)",
            }));
            false
        } else {
            runtime_requested
        };
        if runtime_requested {
            let set = patch_set.unwrap_or("emulator");
            let started = Instant::now();
            let patch_error = |m: String| rejected(format!("runtime patch: {m}"));
            let root = runtime_patch::find_root(self.engine.paths().repo_root.as_deref())
                .map_err(&patch_error)?;
            match runtime_patch::prepare(
                &root,
                self.engine.paths().runtime_cache_dir.as_deref(),
                &bytes,
                set,
            )
            .map_err(&patch_error)?
            {
                runtime_patch::Outcome::AlreadyPatched => {
                    runtime_report =
                        Some(json!({"patched": false, "reason": "the input has a patch record"}));
                }
                runtime_patch::Outcome::Patched(patched) => {
                    runtime_report = Some(json!({
                        "patched": true, "set": patched.set, "cache_hit": patched.cache_hit,
                        "has_runtime": patched.image_id.is_some(),
                        "image_id": patched.image_id.map(|id| patchkit::error::hex(&id)),
                        "modules": patched.modules, "base_sha256": patched.base_sha256,
                        "cache_file": patched.cache_file.display().to_string(),
                        "seconds": started.elapsed().as_secs_f64(),
                    }));
                    base_param.get_or_insert_with(|| patched.base_sha256.clone());
                    stock_base = Some(std::mem::replace(&mut bytes, patched.syx));
                }
            }
        }
        let card_param = p.opt_str("card")?.map(PathBuf::from);
        let patch = match p.opt_str("dsp_patch")? {
            Some(file) => {
                let text = std::fs::read_to_string(file)
                    .map_err(|e| RpcError::io(format!("{file}: {e}")))?;
                Some(DspPatch::parse(&text).map_err(RpcError::bad_params)?)
            }
            None => None,
        };
        let new = Analysis::of(&bytes).map_err(&rejected)?;
        if let Some(expected) = p.opt_str("image_sha256")?
            && new.sha256 != expected
        {
            return Err(rejected(
                "the patched image differs from the saved session".into(),
            ));
        }
        if let Some(patch) = &patch
            && let Some(base) = &patch.base_sha256
            && *base != new.sha256
            && !base.bytes().all(|b| b == b'0')
        {
            return Err(rejected(format!(
                "dsp_patch BASE {base} is not this .syx ({})",
                new.sha256
            )));
        }
        let mut report = json!({
            "syx_sha256": new.sha256, "start_requested": start,
            "main_changed": false, "sections_changed": [],
            "dsp": null, "audio": false, "cache_hit": false, "snapshot_ok": false,
        });
        if let Some(note) = dsp_note {
            report["dsp_choice"] = note;
        }
        if let Some(error) = offers.registry_error {
            report["offers_error"] = json!(error);
        }
        // Fields a caller that loads on behalf of another method (`dev.reload`) adds to the report, the cold boot's included.
        if let Some(extra) = p.get("report_extra").and_then(Value::as_object) {
            for (key, value) in extra {
                if key != "runtime" {
                    report[key.as_str()] = value.clone();
                }
            }
        }
        let kept = if restart {
            self.engine
                .loaded
                .as_ref()
                .filter(|l| l.current == bytes)
                .and_then(|l| l.runtime_info.clone())
        } else {
            None
        };
        if let Some(r) = load_runtime_report(runtime_report, kept) {
            report["runtime"] = r;
        }

        // Running firmware to compare with.
        if self.engine.loaded.is_some() {
            let loaded = self.engine.loaded.as_mut().expect("loaded");
            loaded.ensure_analysis().map_err(&rejected)?;
        }
        if let Some(buttons) = &initial_buttons {
            let base = base_param
                .as_deref()
                .or_else(|| {
                    (!replace)
                        .then(|| self.engine.loaded.as_ref().map(|l| l.base_sha.as_str()))
                        .flatten()
                })
                .unwrap_or(&new.sha256);
            let stock_main = !replace
                && self
                    .engine
                    .loaded
                    .as_ref()
                    .and_then(|l| l.base_analysis.as_ref())
                    .is_some_and(|a| a.main_sha256() == new.main_sha256());
            if base == new.sha256 || stock_main || !cfg!(feature = "sharc") {
                return Err(RpcError::bad_params(
                    "initial_buttons requires a patched coupled cold boot",
                ));
            }
            if !self
                .audio_for_base(base)
                .or_else(|| self.engine.audio().cloned())
                .is_some_and(|a| !a.zero)
            {
                return Err(RpcError::bad_params(
                    "initial_buttons requires configured coupled audio",
                ));
            }
            let registry = plusdrive_format::device_profile::Registry::load()
                .map_err(|e| rejected(e.to_string()))?;
            let (device, _) = registry
                .identify(base)
                .map_err(|e| rejected(e.to_string()))?;
            let panel = device
                .panel
                .as_ref()
                .ok_or_else(|| RpcError::bad_params("initial_buttons requires a panel profile"))?;
            validate_initial_buttons(panel, buttons)?;
        }
        if replace {
            // As `ui_load` always did: forget the running firmware, its card job and its audio setup.
            self.cancel_card();
            let audio = if self.engine.dsp {
                self.audio_for_base(base_param.as_deref().unwrap_or(&new.sha256))
            } else {
                None
            };
            self.engine.set_audio(audio);
            self.card_last = json!({"state": "idle"});
            self.read_error = None;
            self.engine.runtime = None;
            self.engine.loaded = None;
        }
        let have_runtime = self.engine.runtime.is_some() && self.engine.loaded.is_some();
        if let (Some(base), Some(loaded)) = (&base_param, &self.engine.loaded)
            && have_runtime
            && *base != loaded.base_sha
        {
            return Err(rejected(format!(
                "base_sha256 {base} is not the running firmware's base {}",
                loaded.base_sha
            )));
        }

        let job_started = if !have_runtime {
            // First load: stock when the file is a known one (or base_sha256
            // names itself), otherwise a patched build of `base_sha256`.
            let base_sha = base_param.clone().unwrap_or_else(|| new.sha256.clone());
            if base_sha != new.sha256 && stock_base.is_none() {
                let audio = self
                    .audio_for_base(&base_sha)
                    .or_else(|| self.engine.audio().cloned());
                stock_base =
                    first_coupled_stock_base(audio.as_ref(), &base_sha).map_err(&rejected)?;
            }
            let card = card_param
                .clone()
                .or_else(|| self.default_card(&bytes, stock_base.as_deref()));
            // A generic stock ready snapshot contains its own card overlay
            // and card-dependent RAM. A private card needs a ready state
            // built for its own image and checkpoint, even on stock MAIN.
            let private = card
                .as_deref()
                .is_some_and(|image| cards::private_card(image).is_some());
            if base_sha == new.sha256 && !private {
                self.load_stock(bytes, card, new, &mut report, start)?
            } else {
                self.load_patched(
                    bytes,
                    card,
                    new,
                    base_sha,
                    stock_base,
                    &mut report,
                    start,
                    initial_buttons.as_deref(),
                    reply,
                )?
            }
        } else {
            let loaded = self.engine.loaded.as_ref().expect("loaded");
            let running = loaded.current_analysis.clone().expect("analysis");
            let base_analysis = loaded.base_analysis.clone();
            let base_bytes = loaded.base.clone();
            let base_sha = loaded.base_sha.clone();
            let changed = running.changed_sections(&new);
            report["sections_changed"] = json!(changed);
            let main_changed = changed.contains(&new.roles.main);
            report["main_changed"] = main_changed.into();
            if !main_changed && !force {
                if initial_buttons.is_some() {
                    return Err(RpcError::bad_params(
                        "initial_buttons cannot be applied to a hot load",
                    ));
                }
                self.load_hot(bytes, new, running, &mut report)?
            } else {
                // not for a hot load: it keeps the running card
                let card = card_param.or_else(|| self.default_card(&bytes, base_bytes.as_deref()));
                let stock_main = base_analysis
                    .as_ref()
                    .is_some_and(|b| b.main_sha256() == new.main_sha256());
                match base_bytes {
                    Some(base_bytes) if stock_main => self.load_stock_over(
                        base_bytes,
                        bytes,
                        card,
                        new,
                        base_analysis,
                        &mut report,
                        start,
                    )?,
                    base_bytes => self.load_patched(
                        bytes,
                        card,
                        new,
                        base_sha,
                        base_bytes,
                        &mut report,
                        start,
                        initial_buttons.as_deref(),
                        reply,
                    )?,
                }
            }
        };
        // A patch file on top of the .syx.
        if let Some(patch) = patch
            && !job_started
        {
            let ops = patch.ops.len();
            let injected = self
                .engine
                .runtime
                .as_mut()
                .ok_or_else(RpcError::no_firmware)?
                .inject_dsp_patch(patch)
                .map_err(|e| RpcError::new(code::AUDIO_UNAVAILABLE, e))?;
            report["dsp_patch_file"] = json!({"ops": ops, "injected": injected});
            if report["start_used"] == "none" {
                report["start_used"] = "hot-dsp".into();
            }
        }
        if job_started {
            // The cold boot answers when it is ready.
            return Ok(None);
        }
        self.engine.want_auto_no = false;
        report["seconds"] = started.elapsed().as_secs_f64().into();
        self.emit(EngineEvent::FirmwareHotLoaded {
            start_used: report["start_used"].clone(),
        });
        Ok(Some(report))
    }
}
