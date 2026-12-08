//! Booting a patched main with DSP audio: the ready inputs and the store's pair it resolves, the key of the pair and the cold boot on a
//! worker when the store has none.

use super::*;
#[cfg(feature = "sharc")]
use crate::{discard_pair, pair_staging_name};

/// What `load_patched_coupled` did.
pub(crate) enum CoupledLoad {
    /// Installed now (a cached ready pair).
    #[cfg(feature = "sharc")]
    Done,
    /// A worker is cold booting; the request is answered when it is ready.
    #[cfg(feature = "sharc")]
    Started(Ticket),
    /// No coupled inputs for this base; the ColdFire-only path takes over.
    Unavailable(String),
}

impl Engine {
    /// A patched MAIN with DSP audio. The ColdFire boots from the patched bytes with its DSP initialized before ColdFire startup. The
    /// ready pair is cached under `<snapshot root>/<MAIN>-<key>/`: the engine installs a cached pair or runs the cold boot on a
    /// worker thread.
    #[cfg(feature = "sharc")]
    #[allow(clippy::too_many_arguments)]
    pub(in crate::engine) fn load_patched_coupled(
        &mut self,
        host: &mut dyn LoadHost,
        bytes: &[u8],
        card: &Option<PathBuf>,
        new: &Analysis,
        base_sha: &str,
        base_bytes: &Option<Vec<u8>>,
        report: &mut Value,
        start: Start,
        initial_buttons: Option<&[(u8, bool)]>,
        import: Option<&ImportPair>,
    ) -> EngineResult<CoupledLoad> {
        let rejected = |m: String| EngineError::rejected(m);
        let Some(mut audio) = self
            .audio_for_base(base_sha)
            .or_else(|| self.audio().cloned())
        else {
            return Ok(CoupledLoad::Unavailable("no coupled audio inputs".into()));
        };
        let unavailable = |why: String| Ok(CoupledLoad::Unavailable(why));
        let image = match std::fs::canonicalize(&audio.image) {
            Ok(image) => image,
            Err(e) => return unavailable(format!("DSP image {}: {e}", audio.image.display())),
        };
        let dir = image.parent().unwrap_or(Path::new(".")).to_path_buf();
        let cold_idle = dir.join("cold-idle.dsp");
        // The ready inputs must be the base's: SOURCE.json names their .syx.
        if let Some(source) = std::fs::read_to_string(dir.join("SOURCE.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v["syx_sha256"].as_str().map(str::to_string))
            && source != base_sha
        {
            return unavailable(format!(
                "the ready inputs in {} belong to another firmware ({})",
                dir.display(),
                &source[..12.min(source.len())]
            ));
        }
        let main_sha = new
            .main_sha256()
            .ok_or_else(|| rejected("the firmware has no MAIN section".into()))?;
        // A changed DSP starts from raw reset state with the diff applied once,
        // reaches idle, then attaches to the ColdFire. Unchanged DSP restores idle.
        let boot_patch = dsp_boot_patch(base_bytes.as_deref(), new).map_err(&rejected)?;
        let cold_state = boot_patch.as_ref().map(|_| dir.join("cold.state"));
        let startup_state = cold_state.as_deref().unwrap_or(&cold_idle);
        if !startup_state.is_file() {
            if cold_state.is_none() {
                return unavailable(format!(
                    "{} not found (run `mise run emu:ready -- <device>`)",
                    cold_idle.display()
                ));
            }
            return Err(rejected(format!(
                "{} not found; regenerate ready inputs with `mise run emu:ready -- <device> --force`",
                startup_state.display()
            )));
        }
        let mut extra_key = Vec::new();
        // the pair holds the DSP engine's state, which only the core that wrote it can continue: a regenerated core misses
        extra_key.extend_from_slice(b"core:");
        extra_key.extend_from_slice(sharc_core_identity(base_sha).as_bytes());
        // DIGI_COLD_RELAX_FS=1: a cold boot on a card an earlier run used (a saved project) never runs the DT2 filesystem check
        // the readiness contract waits for: ready at the main panel, as after a soft reset
        let relax_fs = std::env::var_os("DIGI_COLD_RELAX_FS").is_some();
        if relax_fs {
            extra_key.extend_from_slice(b"relax-fs:");
        }
        if let (Some(_), Some(dsp)) = (&boot_patch, new.dsp.as_deref()) {
            use sha2::{Digest, Sha256};
            extra_key.extend_from_slice(b"dsp-raw-init-v1:");
            extra_key.extend_from_slice(&Sha256::digest(dsp));
        }
        // what a later load of the same firmware repeats (a fresh load has no guest reset behind it)
        let stable_extra = extra_key.clone();
        // what a boot after a soft reset starts from: the card writes and the RAM the model keeps across the reset (the guest's crash
        // record), written before the first instruction, so the boot and its cached ready pair depend on them
        let state = self.take_cold_state(base_sha);
        if let Some(o) = &state.overlay {
            extra_key.extend_from_slice(b"soft-reset:");
            extra_key.extend_from_slice(&overlay_digest(o));
        }
        if let (Some(_), Some(r)) = (state.keep_range, &state.ram) {
            use sha2::{Digest, Sha256};
            extra_key.extend_from_slice(b"keep-ram:");
            extra_key.extend_from_slice(&Sha256::digest(r));
        }
        // the card's checkpoint, if it names one that this load restores; a cold boot drops the token first (`resume.rs`)
        let core = sharc_core_identity(base_sha);
        let root = self.store.root();
        let resume = plan_resume(
            &root,
            card.as_deref(),
            start.as_str(),
            report.get("cache_note").is_some(),
            (main_sha, &core),
            import,
            || {
                patched_pair_key(
                    main_sha,
                    &image,
                    startup_state,
                    card.as_deref(),
                    &extra_key,
                    self.deliver_exceptions,
                    initial_buttons.unwrap_or_default(),
                    self.store.format(),
                )
            },
        )
        .map_err(&rejected)?;
        let pair = root.join(&resume.stem);
        let (snapshot, dsp_state) = (
            pair.join("digi-audio-m5.snap"),
            pair.join("digi-audio-m5.snap.dsp"),
        );
        audio.image = image.clone();
        audio.snapshot = snapshot.clone();
        audio.state = dsp_state;
        audio.dsp_patch = None;
        audio.automatic = false;
        audio.expected_syx = None;
        let mut install = PatchInstall {
            initial_buttons: initial_buttons.map(<[_]>::to_vec),
            bytes: bytes.to_vec(),
            card: card.clone(),
            new: new.clone(),
            base_sha: base_sha.to_string(),
            base_bytes: base_bytes.clone(),
            audio,
            report: report.clone(),
            dsp_in_boot: boot_patch.is_some(),
            pair: Some(PairInputs {
                main_sha: main_sha.to_string(),
                image: image.clone(),
                cold_state: startup_state.to_path_buf(),
                stable_extra,
                deliver_exceptions: self.deliver_exceptions,
                initial_buttons: initial_buttons.unwrap_or_default().to_vec(),
            }),
        };
        let cache_hit = resume.hit;
        install.report["resume"] = resume.report;
        if cache_hit {
            self.store.used(&pair);
            install.report["start_used"] = "snapshot-cache".into();
            install.report["cache_hit"] = true.into();
            install.report["snapshot_ok"] = true.into();
            install.report["cache_dir"] = pair.display().to_string().into();
            let synced = Self::card_synced(host, card.as_deref());
            let installed = self.install_patched_audio(install, synced);
            self.settle_load(host);
            match installed {
                Ok(done) => {
                    *report = done;
                    return Ok(CoupledLoad::Done);
                }
                Err(e) if start != Start::Snapshot => {
                    // A bad cache: drop it and boot cold.
                    report["cache_note"] = format!("cached pair unusable: {}", e.message).into();
                    discard_pair(&pair);
                    return self.load_patched_coupled(
                        host,
                        bytes,
                        card,
                        new,
                        base_sha,
                        base_bytes,
                        report,
                        Start::Cold,
                        initial_buttons,
                        import,
                    );
                }
                Err(e) => return Err(e),
            }
        }
        if start == Start::Snapshot {
            return Err(rejected(format!(
                "no cached pair for this MAIN ({}); start snapshot never boots cold",
                pair.display()
            )));
        }
        // A cold start publishes through staging; an existing pair stays (first writer wins).
        install.report["start_used"] = "cold".into();
        install.report["cache_dir"] = pair.display().to_string().into();
        // The cold boot writes into a staging dir; one rename publishes the pair (see `publish_pair`).
        let pair_stem = pair
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let staging = root.join(pair_staging_name(&pair_stem));
        let synced = Self::card_synced(host, card.as_deref());
        let ticket = self.spawn_patch_boot(
            CoupledBoot {
                install,
                image,
                cold_idle,
                cold_state,
                boot_patch,
                state,
                relax_env: relax_fs,
                synced,
                start,
                staging,
            },
            pair,
        )?;
        Ok(CoupledLoad::Started(ticket))
    }

    #[cfg(not(feature = "sharc"))]
    #[allow(clippy::too_many_arguments)]
    pub(in crate::engine) fn load_patched_coupled(
        &mut self,
        _host: &mut dyn LoadHost,
        _bytes: &[u8],
        _card: &Option<PathBuf>,
        _new: &Analysis,
        _base_sha: &str,
        _base_bytes: &Option<Vec<u8>>,
        _report: &mut Value,
        _start: Start,
        _initial_buttons: Option<&[(u8, bool)]>,
        _import: Option<&ImportPair>,
    ) -> EngineResult<CoupledLoad> {
        Ok(CoupledLoad::Unavailable(
            "this build has no coupled audio".into(),
        ))
    }
}
