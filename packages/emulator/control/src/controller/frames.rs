//! `framebuffer.get`, `leds.get` and `pcm.tap`: what the guest shows.

use super::*;

impl Controller {
    /// `framebuffer.get {hash?, data?, source?}`: the frame; `hash: true` adds the SHA-256
    /// of its bytes, `data: false` omits them.
    pub(super) fn rpc_framebuffer(&mut self, p: &Params) -> RpcResult {
        let hash = p.opt_bool("hash")?.unwrap_or(false);
        let data = p.opt_bool("data")?.unwrap_or(true);
        let intro = match p.opt_str("source")?.unwrap_or("current") {
            "current" => false,
            "intro" => true,
            _ => {
                return Err(RpcError::new(
                    code::BAD_PARAMS,
                    "source must be current or intro",
                ));
            }
        };
        let (revision, bytes) = self.engine.frame(intro)?;
        let mut frame = json!({
            "revision": revision, "width": 128, "height": 64,
            "format": "oled-1bpp-column-major",
            "note": "byte (7 - y/8) + 8*x, bit y%8",
        });
        if intro {
            frame["source"] = "intro".into();
        }
        if data {
            frame["data_b64"] = base64(&bytes).into();
        }
        if hash {
            frame["sha256"] = firmware::sha256_hex(&bytes).into();
        }
        Ok(frame)
    }

    /// `leds.get`: the panel LEDs as the emulator holds them now, read without
    /// consuming them from the UI.
    pub(super) fn rpc_leds(&mut self) -> RpcResult {
        let (led_revision, leds, rgb) = self.engine.leds()?;
        Ok(json!({"led_revision": led_revision, "leds": leds, "rgb": rgb}))
    }

    pub(super) fn rpc_pcm_tap(&mut self, p: &Params) -> RpcResult {
        let action = p.opt_str("action")?.unwrap_or("report");
        // no firmware, then no native audio, before the action is looked at
        self.engine.pcm_check()?;
        match action {
            "start" => {
                self.engine.pcm_start()?;
                Ok(json!({"started": true}))
            }
            "report" => {
                let tap = self.engine.pcm_report()?;
                Ok(json!({
                    "samples": tap.samples, "seconds": tap.seconds,
                    "rms": tap.rms, "peak": tap.peak,
                    "nonzero": tap.nonzero, "non_finite": tap.non_finite,
                    "sha256": tap.sha256,
                    "window_rms": tap.window_rms,
                }))
            }
            "capture" => {
                let path = p.str("path")?;
                self.engine.pcm_capture(Path::new(path))?;
                Ok(json!({"capturing": path}))
            }
            "capture_stop" => {
                self.engine.pcm_capture_stop()?;
                Ok(json!({"capturing": null}))
            }
            _ => Err(RpcError::bad_params(
                "action is start, report, capture or capture_stop",
            )),
        }
    }
}

#[cfg(test)]
mod tests;
