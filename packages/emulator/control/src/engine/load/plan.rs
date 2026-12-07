//! How a load goes from the running firmware to the new image.

use super::*;

/// The way a load takes, decided from what runs and what is asked for.
pub(crate) enum LoadPlan {
    /// MAIN is unchanged and no restart is forced: write what changed in the DSP and keep the runtime.
    Hot { running: Analysis },
    /// Nothing runs: a stock image restores its ready state, a patched one boots on the base `base_sha` names.
    First { base_sha: String },
    /// The runtime is built again: the base's ready state when MAIN is the base's, else a patched boot.
    Again {
        base: Option<Vec<u8>>,
        base_sha: String,
        base_analysis: Option<Analysis>,
        stock_main: bool,
    },
}

impl Engine {
    /// Whether a runtime and the firmware it runs are both loaded.
    pub(in crate::engine) fn has_firmware(&self) -> bool {
        self.runtime.is_some() && self.loaded.is_some()
    }

    /// Read the sections of the loaded image that a comparison needs.
    pub(crate) fn ensure_analysis(&mut self) -> EngineResult<()> {
        if let Some(loaded) = self.loaded.as_mut() {
            loaded.ensure_analysis().map_err(EngineError::rejected)?;
        }
        Ok(())
    }

    /// Decide the way to the image `new`. A base the request names must be the running firmware's. The report gets the sections that
    /// differ from the running image.
    pub(crate) fn plan_load(
        &self,
        new: &Analysis,
        base_param: Option<&str>,
        force: bool,
        initial_buttons: bool,
        report: &mut Value,
    ) -> EngineResult<LoadPlan> {
        let have_runtime = self.has_firmware();
        if let (Some(base), Some(loaded)) = (base_param, &self.loaded)
            && have_runtime
            && base != loaded.base_sha
        {
            return Err(EngineError::rejected(format!(
                "base_sha256 {base} is not the running firmware's base {}",
                loaded.base_sha
            )));
        }
        if !have_runtime {
            // First load: stock when the file is a known one (or base_sha256 names itself), otherwise a patched build of
            // `base_sha256`.
            let base_sha = base_param.map_or_else(|| new.sha256.clone(), str::to_string);
            return Ok(LoadPlan::First { base_sha });
        }
        let loaded = self.loaded.as_ref().expect("loaded");
        let running = loaded.current_analysis.clone().expect("analysis");
        let changed = running.changed_sections(new);
        report["sections_changed"] = json!(changed);
        let main_changed = changed.contains(&new.roles.main);
        report["main_changed"] = main_changed.into();
        if !main_changed && !force {
            if initial_buttons {
                return Err(EngineError::bad_params(
                    "initial_buttons cannot be applied to a hot load",
                ));
            }
            return Ok(LoadPlan::Hot { running });
        }
        let stock_main = loaded
            .base_analysis
            .as_ref()
            .is_some_and(|b| b.main_sha256() == new.main_sha256());
        Ok(LoadPlan::Again {
            base: loaded.base.clone(),
            base_sha: loaded.base_sha.clone(),
            base_analysis: loaded.base_analysis.clone(),
            stock_main,
        })
    }

    /// Forget the running firmware before a load that replaces it (nothing of it is reused): its runtime, its image and the audio
    /// inputs it ran with; `audio` are the inputs of the firmware that follows.
    pub(crate) fn forget_firmware(&mut self, audio: Option<AudioOptions>) {
        self.set_audio(audio);
        self.runtime = None;
        self.read_error = None;
        self.loaded = None;
    }
}

impl Engine {
    /// The DSP choice of this load and the loads after it.
    pub(crate) fn set_dsp(&mut self, on: bool) {
        self.dsp = on;
    }

    /// `firmware.load {auto_no}`: press NO once the runtime this load installs is ready.
    pub(crate) fn want_auto_no(&mut self, on: bool) {
        self.want_auto_no = on;
    }

    /// An explicit load drops the receipt of the guest flash that installed the running image.
    pub(crate) fn drop_flash_boot(&mut self) {
        self.flash_boot = None;
    }

    /// The runtime report kept for the running image when it is the same bytes (a restart), for the load report.
    pub(crate) fn kept_runtime_info(&self, bytes: &[u8]) -> Option<Value> {
        self.loaded
            .as_ref()
            .filter(|l| l.current == bytes)
            .and_then(|l| l.runtime_info.clone())
    }

    /// What initial buttons are checked against: the base image's SHA-256 the load would patch from, and whether the running image
    /// already has the new image's MAIN.
    pub(crate) fn initial_buttons_base(
        &self,
        base_param: Option<&str>,
        replace: bool,
        new: &Analysis,
    ) -> (String, bool) {
        let base = base_param
            .or_else(|| {
                (!replace)
                    .then(|| self.loaded.as_ref().map(|l| l.base_sha.as_str()))
                    .flatten()
            })
            .unwrap_or(&new.sha256)
            .to_string();
        let stock_main = !replace
            && self
                .loaded
                .as_ref()
                .and_then(|l| l.base_analysis.as_ref())
                .is_some_and(|a| a.main_sha256() == new.main_sha256());
        (base, stock_main)
    }
}
