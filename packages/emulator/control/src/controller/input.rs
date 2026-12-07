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
        let at = self.engine.place_input(at, action)?;
        Ok(json!({"scheduled_at": at}))
    }

    pub(super) fn rpc_tap(&mut self, p: &Params) -> RpcResult {
        let code = p.u8("code")?;
        let hold = p
            .opt_u64("hold")?
            .unwrap_or(40_000_000)
            .clamp(1, 100_000_000);
        let at = p.opt_u64("at_instr")?;
        let (down, up) = self.engine.tap(code, hold, at)?;
        Ok(json!({"scheduled_at": down, "release_at": up}))
    }
}
