//! `firmware.load`, `restart` and `dev.reload`: the parameters and the replies. The engine decides how the guest gets to the new image.

use super::*;
use crate::engine::{DevReload, LoadOutcome, LoadRequest};

pub use crate::engine::MAX_SYX;

impl Controller {
    pub(super) fn rpc_restart(
        &mut self,
        p: &Params,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        let auto_no = p.opt_bool("auto_no")?.unwrap_or(false);
        let outcome = {
            let (engine, mut host) = self.engine_host();
            engine.restart(&mut host, auto_no)
        };
        self.answer_load(outcome, reply)
    }

    pub(super) fn rpc_firmware_load(
        &mut self,
        p: &Params,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        let path = p.str("syx")?;
        let bytes = std::fs::read(path).map_err(|e| RpcError::io(format!("{path}: {e}")))?;
        if let Some(expected) = p.opt_str("source_sha256")?
            && firmware::sha256_hex(&bytes) != expected
        {
            return Err(RpcError::new(
                code::FIRMWARE_REJECTED,
                "the selected firmware differs from the saved session",
            ));
        }
        self.firmware_load(p, bytes, reply)
    }

    /// `dev.reload {modules_dir?, swap_modules?, build?}`: bring the running session to the module objects as they are on disk now, by
    /// the cheapest correct way (`Engine::dev_reload`).
    pub(super) fn rpc_dev_reload(
        &mut self,
        p: &Params,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        let swap_modules = match p.get("swap_modules") {
            Some(Value::Array(a)) => Some(
                a.iter()
                    .map(|v| {
                        v.as_str().map(str::to_string).ok_or_else(|| {
                            RpcError::bad_params("swap_modules is a list of module ids")
                        })
                    })
                    .collect::<Result<_, _>>()?,
            ),
            Some(_) => return Err(RpcError::bad_params("swap_modules is a list of module ids")),
            None => None,
        };
        let request = DevReload {
            modules_dir: p.opt_str("modules_dir")?.map(PathBuf::from),
            swap_modules,
            build: p.opt_bool("build")?.unwrap_or(false),
        };
        let outcome = {
            let (engine, mut host) = self.engine_host();
            engine.dev_reload(&mut host, request)
        };
        self.answer_load(outcome, reply)
    }

    /// `firmware.load`: parse the request and hand the image to the engine.
    pub(super) fn firmware_load(
        &mut self,
        p: &Params,
        bytes: Vec<u8>,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        let request = load_request(p)?;
        let outcome = {
            let (engine, mut host) = self.engine_host();
            engine.firmware_load(&mut host, request, bytes)
        };
        self.answer_load(outcome, reply)
    }

    /// A load ended: its report, or the boot that answers the request when it is ready.
    fn answer_load(
        &mut self,
        outcome: engine::EngineResult<LoadOutcome>,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        match outcome? {
            LoadOutcome::Report(report) => Ok(Some(report)),
            LoadOutcome::Started(ticket) => {
                self.replies.insert(ticket, reply.clone());
                Ok(None)
            }
        }
    }
}

/// The `firmware.load` parameters, typed, with the files they name read.
fn load_request(p: &Params) -> Result<LoadRequest, RpcError> {
    let start = engine::Start::parse(p.opt_str("start")?.unwrap_or("auto"))
        .ok_or_else(|| RpcError::bad_params("start is auto, snapshot or cold"))?;
    let initial_buttons = engine::parse_initial_buttons(p.get("initial_buttons"))?;
    let dsp_patch = match p.opt_str("dsp_patch")? {
        Some(file) => {
            let text =
                std::fs::read_to_string(file).map_err(|e| RpcError::io(format!("{file}: {e}")))?;
            Some(DspPatch::parse(&text).map_err(RpcError::bad_params)?)
        }
        None => None,
    };
    Ok(LoadRequest {
        start,
        initial_buttons,
        resume_pair: parse_resume_pair(p.get("resume_pair"))?,
        force: p.opt_bool("force")?.unwrap_or(false),
        auto_no: p.opt_bool("auto_no")?.unwrap_or(false),
        base_sha256: p.opt_str("base_sha256")?.map(str::to_ascii_lowercase),
        runtime: p.opt_bool("runtime")?.unwrap_or(false),
        patch_set: p.opt_str("patch_set")?.map(str::to_string),
        replace: p.opt_bool("replace")?.unwrap_or(false),
        restart: p.opt_bool("restart")?.unwrap_or(false),
        dsp: p.opt_bool("dsp")?,
        card: p.opt_str("card")?.map(PathBuf::from),
        dsp_patch,
        image_sha256: p.opt_str("image_sha256")?.map(str::to_string),
        report_extra: p.get("report_extra").and_then(Value::as_object).cloned(),
    })
}

#[cfg(test)]
mod tests;
