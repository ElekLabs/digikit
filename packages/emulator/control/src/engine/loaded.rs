//! The firmware the controller has loaded: its bytes, card, base image and the inputs of its ready pair.

use super::*;

pub(crate) struct Loaded {
    /// The .syx the DSP audio profile and the device profile belong to, when
    /// known (a first load of an already patched .syx has none).
    pub(crate) base: Option<Vec<u8>>,
    pub(crate) base_sha: String,
    /// The firmware as running now (the base plus injected changes).
    pub(crate) current: Vec<u8>,
    /// The patch report belongs to these installed bytes, never to a load still in progress.
    pub(crate) runtime_info: Option<Value>,
    pub(crate) card: Option<PathBuf>,
    pub(crate) base_analysis: Option<Analysis>,
    pub(crate) current_analysis: Option<Analysis>,
    /// What the key of this load's ready pair came from, without the card: `checkpoint` publishes under the key the next load of the
    /// same card computes. `None` unless a coupled patched load installed the runtime.
    #[cfg_attr(not(feature = "sharc"), allow(dead_code))]
    pub(crate) pair: Option<PairInputs>,
}

/// The inputs of a ready pair's key besides the card (see `patched_pair_key`): what a later load of the same firmware repeats.
/// The soft-reset overlay and the kept RAM of a boot that followed a guest reset are not here: a fresh load has none.
#[derive(Clone)]
#[cfg_attr(not(feature = "sharc"), allow(dead_code))]
pub(crate) struct PairInputs {
    pub(crate) main_sha: String,
    pub(crate) image: PathBuf,
    pub(crate) cold_state: PathBuf,
    pub(crate) stable_extra: Vec<u8>,
    pub(crate) deliver_exceptions: bool,
    pub(crate) initial_buttons: Vec<(u8, bool)>,
}

impl Loaded {
    pub(crate) fn stock(bytes: Vec<u8>, card: Option<PathBuf>) -> Self {
        Self {
            base_sha: firmware::sha256_hex(&bytes),
            base: Some(bytes.clone()),
            runtime_info: patch_runtime_info(&bytes),
            current: bytes,
            card,
            base_analysis: None,
            current_analysis: None,
            pair: None,
        }
    }
    /// A patched image loaded as stock (the daemon's command line) is its own base here. Its patch record names the real base:
    /// take the stock image of that SHA-256 from `firmware/` (the ready inputs and the DSP at boot belong to the base).
    pub(crate) fn find_base(&mut self) -> Result<(), String> {
        if self.base.as_deref() != Some(self.current.as_slice()) {
            return Ok(());
        }
        let Some(record) = patchkit::verify::patch_record(&self.current).ok().flatten() else {
            return Ok(());
        };
        if record.base_sha256 == self.base_sha {
            return Ok(());
        }
        let registry =
            plusdrive_format::device_profile::Registry::load().map_err(|e| e.to_string())?;
        let name = registry
            .identify(&record.base_sha256)
            .map_err(|e| format!("the patched image's base is not a known firmware: {e}"))?
            .1
            .filename
            .clone()
            .ok_or("the base firmware has no file name in its device file")?;
        // `$DIGI_FIRMWARE_DIR`, else `firmware/` of the working directory or an ancestor of the executable (as `devices/`)
        let mut dirs: Vec<PathBuf> = Vec::new();
        if let Some(dir) = std::env::var_os("DIGI_FIRMWARE_DIR") {
            dirs.push(dir.into());
        } else {
            if let Ok(cwd) = std::env::current_dir() {
                dirs.extend(cwd.ancestors().map(|a| a.join("firmware")));
            }
            if let Ok(exe) = std::env::current_exe() {
                dirs.extend(exe.ancestors().skip(1).map(|a| a.join("firmware")));
            }
        }
        let bytes = dirs
            .iter()
            .find_map(|dir| std::fs::read(dir.join(&name)).ok())
            .ok_or_else(|| format!("the patched image's base firmware/{name} was not found"))?;
        if firmware::sha256_hex(&bytes) != record.base_sha256 {
            return Err(format!(
                "firmware/{name} is not the base this image was patched from"
            ));
        }
        self.base_sha = record.base_sha256;
        self.base = Some(bytes);
        self.base_analysis = None;
        Ok(())
    }
    pub(crate) fn ensure_analysis(&mut self) -> Result<(), String> {
        if self.current_analysis.is_none() {
            self.current_analysis = Some(Analysis::of(&self.current)?);
        }
        if self.base_analysis.is_none() {
            self.base_analysis = match &self.base {
                Some(base) if *base == self.current => self.current_analysis.clone(),
                Some(base) => Some(Analysis::of(base)?),
                None => None,
            };
        }
        Ok(())
    }
}
