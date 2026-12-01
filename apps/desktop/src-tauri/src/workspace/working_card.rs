//! The emulator transport adapter. Bundles also accept a fake working card.
use super::{
    bundle::{CardCheckpoint, WorkingCard},
    document::problem,
    resume::{Declined, ResumePoint},
};
use digi_control::{Handle, proto::code};
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

/// Emulated seconds the controller may step to reach a point it can save at; the wall-clock bound is the caller's.
const WITHIN_S: f64 = 5.0;

impl WorkingCard for Handle {
    fn path(&self) -> Result<PathBuf, String> {
        let status = self.call("status", json!({})).map_err(problem)?;
        status["firmware"]["card"]
            .as_str()
            .map(PathBuf::from)
            .ok_or("boot an emulator with a card first".into())
    }

    fn read(&self, card: &Path) -> Result<CardCheckpoint, String> {
        let tmp = tempfile::NamedTempFile::new().map_err(problem)?;
        let result = self
            .call(
                "card.overlay",
                json!({
                    "path": tmp.path(), "card": card, "require_ready": true,
                }),
            )
            .map_err(problem)?;
        Ok(CardCheckpoint::new(
            fs::read(tmp.path()).map_err(problem)?,
            result["syx_sha256"]
                .as_str()
                .ok_or("no mounted firmware")?
                .into(),
            result["base_sha256"]
                .as_str()
                .ok_or("no mounted firmware base")?
                .into(),
            result["dsp_enabled"]
                .as_bool()
                .ok_or("no mounted DSP mode")?,
        ))
    }

    fn checkpoint(&self, card: &Path, bound: Duration) -> Result<ResumePoint, Declined> {
        let asked = json!({"card": card, "within_s": WITHIN_S});
        match self.call_within("checkpoint", asked, Some(bound)) {
            Ok(saved) => {
                let field = |name: &str| saved[name].as_str().map(str::to_string);
                match (field("resume"), field("main"), field("core")) {
                    (Some(token), Some(main), Some(core)) => Ok(ResumePoint { token, main, core }),
                    _ => Err(Declined::Failed(
                        "the checkpoint answer is incomplete".into(),
                    )),
                }
            }
            // the runtime is no coupled pair, or there is no card to resume on: not an error of this save
            Err(e) if e.code == code::AUDIO_UNAVAILABLE || e.code == code::BAD_PARAMS => {
                Err(Declined::Unsupported)
            }
            Err(e) => {
                if e.code == code::TIMEOUT {
                    // the job outlives the wait: stop it, so the card can be read
                    let _ = self.call("job.cancel", json!({}));
                }
                Err(Declined::Failed(e.message))
            }
        }
    }

    fn device_folder(&self, device: &str) -> Result<Option<PathBuf>, String> {
        let folder = self
            .call("card.device_folder", json!({ "device": device }))
            .map_err(problem)?;
        Ok(folder["folder"].as_str().map(PathBuf::from))
    }
}
