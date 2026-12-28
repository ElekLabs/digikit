//! Loading a stock image: cold, and over the running one with a DSP diff.

use super::*;

impl Engine {
    /// First load of a known firmware, as the webview does it. `synced` says the card comes from a synced card folder.
    pub fn load_stock(
        &mut self,
        bytes: Vec<u8>,
        card: Option<PathBuf>,
        new: Analysis,
        report: &mut Value,
        start: Start,
        synced: bool,
    ) -> EngineResult<()> {
        // A firmware with a DSP restores a ready snapshot (it holds the DSP state); one
        // without a DSP has none and boots cold. The roles come from the registry, or from the stock
        // base a patch record names, so a patched image answers as its base does.
        if start == Start::Cold && new.roles.dsp.is_some() {
            return Err(EngineError::bad_params(
                "start cold needs a patched MAIN; a stock firmware restores its snapshot",
            ));
        }
        let (runtime, error) = self
            .build_runtime(&bytes, card.clone(), synced)
            .map_err(EngineError::rejected)?;
        report["audio"] = runtime.has_audio().into();
        report["snapshot_ok"] = (runtime.has_audio() || runtime.without_engine()).into();
        report["start_used"] = if runtime.has_audio() || runtime.without_engine() {
            "snapshot"
        } else {
            "cold"
        }
        .into();
        let mut loaded = Loaded::stock(bytes, card.clone());
        if let Some(set) = report
            .get("runtime")
            .filter(|r| r["patched"] == true && r["set"].is_string())
        {
            loaded.runtime_info = Some(set.clone());
        }
        loaded.base_analysis = Some(new.clone());
        loaded.current_analysis = Some(new);
        self.loaded = Some(loaded);
        self.install(runtime, error);
        self.note_install(InstalledAs::Stock, card);
        self.emit(EngineEvent::SessionStarted {
            reason: "firmware.load",
        });
        Ok(())
    }

    /// The running firmware has the same MAIN as `new` or `new`'s MAIN is the
    /// base's: rebuild from the base (snapshot restore with audio) and
    /// re-apply the DSP difference.
    #[allow(clippy::too_many_arguments)]
    pub fn load_stock_over(
        &mut self,
        base_bytes: Vec<u8>,
        bytes: Vec<u8>,
        card: Option<PathBuf>,
        new: Analysis,
        base_analysis: Option<Analysis>,
        report: &mut Value,
        start: Start,
        synced: bool,
    ) -> EngineResult<()> {
        if start == Start::Cold && new.roles.dsp.is_some() {
            return Err(EngineError::bad_params(
                "start cold is for a patched MAIN; this MAIN is the base's",
            ));
        }
        let (runtime, error) = self
            .build_runtime(&base_bytes, card.clone(), synced)
            .map_err(EngineError::rejected)?;
        report["audio"] = runtime.has_audio().into();
        report["snapshot_ok"] = (runtime.has_audio() || runtime.without_engine()).into();
        report["start_used"] = if runtime.has_audio() || runtime.without_engine() {
            "snapshot"
        } else {
            "cold"
        }
        .into();
        let base_sha = firmware::sha256_hex(&base_bytes);
        self.loaded = Some(Loaded {
            base: Some(base_bytes),
            base_sha,
            runtime_info: installed_runtime_info(&bytes, report),
            current: HashedImage::new(bytes.clone()),
            card: card.clone(),
            base_analysis: base_analysis.clone(),
            current_analysis: Some(new.clone()),
            pair: None,
        });
        self.install(runtime, error);
        self.note_install(InstalledAs::StockOver, card);
        self.emit(EngineEvent::SessionChanged {
            reason: "firmware.load",
        });
        // DSP words that differ from the base.
        if let (Some(base), Some(new_dsp)) = (base_analysis.and_then(|b| b.dsp), new.dsp)
            && base != new_dsp
        {
            let diff = firmware::dsp_diff(&base, &new_dsp).map_err(EngineError::rejected)?;
            report["dsp"] = self.inject_diff(diff)?;
        }
        Ok(())
    }
}
