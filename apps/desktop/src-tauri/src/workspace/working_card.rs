//! The emulator transport adapter. Bundles also accept a fake working card.
use super::{
    bundle::{CardCheckpoint, WorkingCard},
    document::problem,
    resume::{Deadline, Declined, ResumePoint},
};
use digi_control::{Handle, proto::code};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

/// The controller as a working card needs it: one method call, optionally given up on after a wall-clock limit (`TIMEOUT`).
pub(super) trait Controller {
    fn call_within(
        &self,
        method: &str,
        params: Value,
        limit: Option<Duration>,
    ) -> digi_control::proto::RpcResult;
}

impl Controller for Handle {
    fn call_within(
        &self,
        method: &str,
        params: Value,
        limit: Option<Duration>,
    ) -> digi_control::proto::RpcResult {
        Handle::call_within(self, method, params, limit)
    }
}

/// Emulated seconds the controller may step to reach a point it can save at; the wall-clock bound is the caller's.
const WITHIN_S: f64 = 5.0;

impl<C: Controller> WorkingCard for C {
    fn path(&self) -> Result<PathBuf, String> {
        card_path(self, None)
    }

    fn path_by(&self, deadline: &Deadline) -> Result<PathBuf, String> {
        card_path(self, Some(deadline.remaining()))
    }

    fn read(&self, card: &Path) -> Result<CardCheckpoint, String> {
        read_card(self, card, None)
    }

    fn read_by(&self, card: &Path, deadline: &Deadline) -> Result<CardCheckpoint, String> {
        read_card(self, card, Some(deadline.remaining()))
    }

    fn checkpoint(&self, card: &Path, deadline: &Deadline) -> Result<ResumePoint, Declined> {
        let asked = json!({"card": card, "within_s": WITHIN_S});
        match self.call_within("checkpoint", asked, Some(deadline.remaining())) {
            Ok(saved) => {
                let field = |name: &str| saved[name].as_str().map(str::to_string);
                match (field("resume"), field("main"), field("core"), field("dir")) {
                    (Some(token), Some(main), Some(core), Some(dir)) => Ok(ResumePoint {
                        token,
                        main,
                        core,
                        dir: dir.into(),
                    }),
                    _ => Err(Declined::Failed(
                        "the checkpoint answer is incomplete".into(),
                    )),
                }
            }
            // the runtime is no coupled pair, or there is no card to resume on: not an error of this save
            Err(e) if e.code == code::AUDIO_UNAVAILABLE || e.code == code::BAD_PARAMS => {
                Err(Declined::Unsupported)
            }
            Err(e) if e.code == code::TIMEOUT => {
                // The job outlives the wait: stop it, so it cannot write the card's files after the save has gone on. The wait for that
                // is what is left of the deadline and its grace; at quit the grace is none, and the stop is sent without waiting.
                let _ = self.call_within("job.cancel", json!({}), Some(deadline.to_stop()));
                Err(Declined::TimedOut)
            }
            Err(e) => Err(Declined::Failed(e.message)),
        }
    }

    fn device_folder(&self, device: &str) -> Result<Option<PathBuf>, String> {
        let folder = self
            .call_within("card.device_folder", json!({ "device": device }), None)
            .map_err(problem)?;
        Ok(folder["folder"].as_str().map(PathBuf::from))
    }
}

/// The card the emulator runs, as its status says; given up on after `limit`.
fn card_path(controller: &impl Controller, limit: Option<Duration>) -> Result<PathBuf, String> {
    let status = controller
        .call_within("status", json!({}), limit)
        .map_err(problem)?;
    status["firmware"]["card"]
        .as_str()
        .map(PathBuf::from)
        .ok_or("boot an emulator with a card first".into())
}

/// The card's overlay and the identity of the running firmware, as the controller dumps them; given up on after `limit`.
fn read_card(
    controller: &impl Controller,
    card: &Path,
    limit: Option<Duration>,
) -> Result<CardCheckpoint, String> {
    let tmp = tempfile::NamedTempFile::new().map_err(problem)?;
    let result = controller
        .call_within(
            "card.overlay",
            json!({
                "path": tmp.path(), "card": card, "require_ready": true,
            }),
            limit,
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
