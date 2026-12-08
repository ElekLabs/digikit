//! A `firmware.load` as the engine takes it: typed, with the files already read, and what it answers with.

use sharc_peer::dsp_patch::DspPatch;

use super::*;

/// What a load asks for. The plumbing parses the request and reads its files; the engine decides what it means.
pub struct LoadRequest {
    pub start: Start,
    /// The button transitions the cold boot starts with (a patched coupled load only).
    pub initial_buttons: Option<Vec<(u8, bool)>>,
    pub force: bool,
    /// Press NO once the runtime this load installs is ready.
    pub auto_no: bool,
    /// The stock image a patched one is made from (lowercase hex).
    pub base_sha256: Option<String>,
    /// Patch the stock image with the device's patch set here (cached); a patched input is left as it is.
    pub runtime: bool,
    pub patch_set: Option<String>,
    /// Load as the first firmware: nothing of the running one is reused.
    pub replace: bool,
    pub restart: bool,
    /// The DSP choice of this load and the loads after it.
    pub dsp: Option<bool>,
    pub card: Option<PathBuf>,
    pub dsp_patch: Option<DspPatch>,
    /// The SHA-256 the patched image must have.
    pub image_sha256: Option<String>,
    /// Fields a caller that loads on behalf of another method (`dev.reload`) adds to the report, the cold boot's included.
    /// A snapshot pair from outside the store the first coupled plan admits (a patched coupled load only).
    pub resume_pair: Option<ImportPair>,
    pub report_extra: Option<serde_json::Map<String, Value>>,
}

impl Default for LoadRequest {
    fn default() -> Self {
        Self {
            start: Start::Auto,
            initial_buttons: None,
            force: false,
            auto_no: false,
            base_sha256: None,
            runtime: false,
            patch_set: None,
            replace: false,
            restart: false,
            dsp: None,
            card: None,
            dsp_patch: None,
            image_sha256: None,
            resume_pair: None,
            report_extra: None,
        }
    }
}

/// How a load ended.
pub enum LoadOutcome {
    /// The firmware is installed: the report.
    Report(Value),
    /// A boot runs; the request is answered when it is ready (the ticket of the job or the worker).
    Started(Ticket),
}
