//! Input requests: buttons, knobs and taps, placed now or at an emulated time.

use super::*;

impl Controller {
    pub(super) fn rpc_input(&mut self, method: &str, p: &Params) -> RpcResult {
        let action = if method == "input.button" {
            Action::Button {
                code: p.u8("code")?,
                down: p.opt_bool("down")?.unwrap_or(true),
            }
        } else {
            Action::Turn {
                encoder: p.u8("encoder")?,
                detents: i32::try_from(p.opt_i64("detents")?.unwrap_or(1))
                    .map_err(|_| RpcError::bad_params("detents out of range"))?,
            }
        };
        let at = p.opt_u64("at_instr")?;
        self.place_input(at, action)
            .map(|at| json!({"scheduled_at": at}))
    }

    /// Fire now (no `at`, or already due) or queue for `at`; the instruction
    /// count the input lands at.
    pub(super) fn place_input(&mut self, at: Option<u64>, action: Action) -> Result<u64, RpcError> {
        let runtime = self.runtime.as_mut().ok_or_else(RpcError::no_firmware)?;
        let elapsed = runtime.elapsed_emulated();
        match at {
            None => {
                scenario::fire(runtime, action).map_err(RpcError::bad_params)?;
                Ok(elapsed)
            }
            Some(at) if at < elapsed => Err(RpcError::bad_params(format!(
                "at_instr {at} is in the past (elapsed {elapsed})"
            ))),
            Some(at) if at == elapsed => {
                scenario::fire(runtime, action).map_err(RpcError::bad_params)?;
                Ok(at)
            }
            Some(at) => {
                let index = self.schedule.partition_point(|s| s.at <= at);
                self.schedule.insert(index, Scheduled { at, action });
                Ok(at)
            }
        }
    }

    pub(super) fn rpc_tap(&mut self, p: &Params) -> RpcResult {
        let code = p.u8("code")?;
        let hold = p
            .opt_u64("hold")?
            .unwrap_or(40_000_000)
            .clamp(1, 100_000_000);
        let at = p.opt_u64("at_instr")?;
        let down = self.place_input(at, Action::Button { code, down: true })?;
        let up = self.place_input(Some(down + hold), Action::Button { code, down: false })?;
        Ok(json!({"scheduled_at": down, "release_at": up}))
    }
}
