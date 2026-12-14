//! `firmware.load`: decide how to get from the running firmware to the new bytes (the design's "Firmware injection"), do it and report.

use super::*;
use crate::runtime_patch;

/// The largest image a load takes.
pub const MAX_SYX: usize = 32 * 1024 * 1024;

impl Engine {
    /// Load firmware. The load reads the DSP choice in force, so a `dsp` request is applied first and put back when the load fails: a
    /// rejected image must not change the choice of the running firmware.
    pub fn firmware_load(
        &mut self,
        host: &mut dyn LoadHost,
        request: LoadRequest,
        bytes: Vec<u8>,
    ) -> EngineResult<LoadOutcome> {
        let before = self.dsp_enabled();
        let result = self.firmware_load_inner(host, request, bytes);
        if result.is_err() {
            self.set_dsp(before);
        } else {
            self.drop_flash_boot();
        }
        result
    }

    /// `restart`: load the running image again, forced, on the card it runs (a card built from the device's folder is built again
    /// from the folder as it is now: a folder chosen in the Card panel applies here).
    pub fn restart(&mut self, host: &mut dyn LoadHost, auto_no: bool) -> EngineResult<LoadOutcome> {
        let Some(loaded) = self.loaded.as_ref() else {
            return Err(EngineError::no_firmware());
        };
        let own = host.auto_card_image();
        let request = LoadRequest {
            force: true,
            restart: true,
            auto_no,
            card: loaded.card.clone().filter(|c| Some(c) != own.as_ref()),
            ..LoadRequest::default()
        };
        let current = loaded.current.clone();
        self.firmware_load(host, request, current)
    }

    fn firmware_load_inner(
        &mut self,
        host: &mut dyn LoadHost,
        request: LoadRequest,
        mut bytes: Vec<u8>,
    ) -> EngineResult<LoadOutcome> {
        if self.job_running() || self.patch_booting() {
            return Err(host.busy(self, "loading firmware"));
        }
        if bytes.len() > MAX_SYX {
            return Err(EngineError::rejected("firmware image exceeds 32 MiB"));
        }
        host.before_load(self);
        host.note_next_auto(None);
        let started = Instant::now();
        let LoadRequest {
            start,
            initial_buttons,
            force,
            auto_no,
            base_sha256: mut base_param,
            runtime: runtime_requested,
            patch_set,
            replace,
            restart,
            dsp,
            card: card_param,
            dsp_patch: patch,
            image_sha256,
            resume_pair,
            report_extra,
        } = request;
        // a recording boots cold: a restored runtime skips the init it is to see
        let start = self.coverage.start_for(start);
        self.want_auto_no(auto_no);
        // `runtime`: patch the stock image with the device's patch set here (cached); a patched input is left as it is.
        if patch_set.is_some() && !runtime_requested {
            return Err(EngineError::bad_params("patch_set needs runtime: true"));
        }
        // The image's device decides which of the caller's preferences apply (the UI sends its own unconditionally).
        let offers = LoadOffers::of(&bytes);
        let mut dsp_note = None;
        // `dsp`: the DSP choice of this load and the loads after it (true when the controller started without `--no-dsp`).
        if let Some(dsp) = dsp {
            if !offers.dsp_choice {
                dsp_note = Some(json!({
                    "requested": dsp, "in_force": self.dsp_enabled(), "applied": false,
                    "reason": "device has no DSP choice",
                }));
            } else if dsp != self.dsp_enabled() && !replace {
                return Err(EngineError::bad_params(
                    "dsp changes with replace: true (a load that starts the firmware over)",
                ));
            } else {
                self.set_dsp(dsp);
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
            let set = patch_set.as_deref().unwrap_or("emulator");
            let started = Instant::now();
            let patch_error = |m: String| EngineError::rejected(format!("runtime patch: {m}"));
            let root = runtime_patch::find_root(self.paths().repo_root.as_deref())
                .map_err(&patch_error)?;
            match runtime_patch::prepare(
                &root,
                self.paths().runtime_cache_dir.as_deref(),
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
                        "image_id": patched.image_id.map(|id| patchkit_firmware::error::hex(&id)),
                        "modules": patched.modules, "base_sha256": patched.base_sha256,
                        "cache_file": patched.cache_file.display().to_string(),
                        "seconds": started.elapsed().as_secs_f64(),
                    }));
                    base_param.get_or_insert_with(|| patched.base_sha256.clone());
                    stock_base = Some(std::mem::replace(&mut bytes, patched.syx));
                }
            }
        }
        let new = Analysis::of(&bytes).map_err(EngineError::rejected)?;
        if let Some(expected) = &image_sha256
            && new.sha256 != *expected
        {
            return Err(EngineError::rejected(
                "the patched image differs from the saved session",
            ));
        }
        if let Some(patch) = &patch
            && let Some(base) = &patch.base_sha256
            && *base != new.sha256
            && !base.bytes().all(|b| b == b'0')
        {
            return Err(EngineError::rejected(format!(
                "dsp_patch BASE {base} is not this .syx ({})",
                new.sha256
            )));
        }
        let mut report = json!({
            "syx_sha256": new.sha256, "start_requested": start.as_str(),
            "main_changed": false, "sections_changed": [],
            "dsp": null, "audio": false, "cache_hit": false, "snapshot_ok": false,
        });
        if let Some(note) = dsp_note {
            report["dsp_choice"] = note;
        }
        if let Some(error) = offers.registry_error {
            report["offers_error"] = json!(error);
        }
        if let Some(extra) = &report_extra {
            for (key, value) in extra {
                if key != "runtime" {
                    report[key.as_str()] = value.clone();
                }
            }
        }
        let kept = if restart {
            self.kept_runtime_info(&bytes)
        } else {
            None
        };
        if let Some(r) = load_runtime_report(runtime_report, kept) {
            report["runtime"] = r;
        }

        // Running firmware to compare with.
        self.ensure_analysis()?;
        if let Some(buttons) = &initial_buttons {
            let (base, stock_main) =
                self.initial_buttons_base(base_param.as_deref(), replace, &new);
            let base = base.as_str();
            if base == new.sha256 || stock_main || !cfg!(feature = "sharc") {
                return Err(EngineError::bad_params(
                    "initial_buttons requires a patched coupled cold boot",
                ));
            }
            if !self
                .audio_for_base(base)
                .or_else(|| self.audio().cloned())
                .is_some_and(|a| !a.without_engine())
            {
                return Err(EngineError::bad_params(
                    "initial_buttons requires configured coupled audio",
                ));
            }
            let registry = plusdrive_format::device_profile::Registry::load()
                .map_err(|e| EngineError::rejected(e.to_string()))?;
            let (device, _) = registry
                .identify(base)
                .map_err(|e| EngineError::rejected(e.to_string()))?;
            let panel = device.panel.as_ref().ok_or_else(|| {
                EngineError::bad_params("initial_buttons requires a panel profile")
            })?;
            validate_initial_buttons(panel, buttons)?;
        }
        if replace {
            // As `ui_load` always did: forget the running firmware, its card job and its audio setup.
            host.forget_card_job();
            let audio = if self.dsp_enabled() {
                self.audio_for_base(base_param.as_deref().unwrap_or(&new.sha256))
            } else {
                None
            };
            self.forget_firmware(audio);
        }
        let plan = self.plan_load(
            &new,
            base_param.as_deref(),
            force,
            initial_buttons.is_some(),
            &mut report,
        )?;

        let started_boot = match plan {
            LoadPlan::First { base_sha } => {
                // First load: stock when the file is a known one (or base_sha256 names itself), otherwise a patched build of
                // `base_sha256`.
                if base_sha != new.sha256 && stock_base.is_none() {
                    let audio = self
                        .audio_for_base(&base_sha)
                        .or_else(|| self.audio().cloned());
                    stock_base = first_coupled_stock_base(audio.as_ref(), &base_sha)
                        .map_err(EngineError::rejected)?;
                }
                let card = match card_param.clone() {
                    Some(card) => Some(card),
                    None => self.default_card(host, &bytes, stock_base.as_deref()),
                };
                // A generic stock ready snapshot contains its own card overlay and card-dependent RAM. A private card needs a
                // ready state built for its own image and checkpoint, even on stock MAIN.
                let private = card
                    .as_deref()
                    .is_some_and(|image| cards::private_card(image).is_some());
                if base_sha == new.sha256 && !private {
                    self.load_stock_settled(host, bytes, card, new, &mut report, start)?;
                    None
                } else {
                    self.load_patched(
                        host,
                        bytes,
                        card,
                        new,
                        base_sha,
                        stock_base,
                        &mut report,
                        start,
                        initial_buttons.as_deref(),
                        resume_pair.as_ref(),
                    )?
                }
            }
            LoadPlan::Hot { running } => {
                self.load_hot(bytes, new, running, &mut report)?;
                None
            }
            LoadPlan::Again {
                base: base_bytes,
                base_sha,
                base_analysis,
                stock_main,
            } => {
                // not for a hot load: it keeps the running card
                let card = match card_param {
                    Some(card) => Some(card),
                    None => self.default_card(host, &bytes, base_bytes.as_deref()),
                };
                match base_bytes {
                    Some(base_bytes) if stock_main => {
                        self.load_stock_over_settled(
                            host,
                            base_bytes,
                            bytes,
                            card,
                            new,
                            base_analysis,
                            &mut report,
                            start,
                        )?;
                        None
                    }
                    base_bytes => self.load_patched(
                        host,
                        bytes,
                        card,
                        new,
                        base_sha,
                        base_bytes,
                        &mut report,
                        start,
                        initial_buttons.as_deref(),
                        resume_pair.as_ref(),
                    )?,
                }
            }
        };
        // A patch file on top of the .syx.
        if let Some(patch) = patch
            && started_boot.is_none()
        {
            self.inject_patch_file(patch, &mut report)?;
        }
        if let Some(ticket) = started_boot {
            // The cold boot answers when it is ready.
            return Ok(LoadOutcome::Started(ticket));
        }
        self.want_auto_no(false);
        report["seconds"] = started.elapsed().as_secs_f64().into();
        self.emit(EngineEvent::FirmwareHotLoaded {
            start_used: report["start_used"].clone(),
        });
        Ok(LoadOutcome::Report(report))
    }
}
