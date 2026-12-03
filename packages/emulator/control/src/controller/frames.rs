//! What the guest shows: the framebuffer, the LEDs and the PCM tap, and the frame a chunk held back for the webview.

use super::*;

impl Controller {
    /// Give the webview a frame a control chunk consumed.
    pub(super) fn with_held(&mut self, mut snapshot: Snapshot) -> Snapshot {
        if snapshot.frame.is_none() {
            snapshot.frame = self.held_frame.take();
        } else {
            self.held_frame = None;
        }
        if snapshot.leds.is_none() {
            if let Some((leds, rgb)) = self.held_leds.take() {
                snapshot.leds = Some(leds);
                snapshot.rgb = rgb;
            }
        } else {
            self.held_leds = None;
        }
        snapshot
    }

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
        self.with_runtime(|r| {
            let (revision, bytes) = if intro {
                r.intro_frame()
            } else {
                r.current_frame()
            }
            .map(|(revision, bytes)| (revision, bytes.to_vec()))
            .ok_or_else(|| RpcError::new(code::GUEST_FAULT, "no frame yet"))?;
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
        })
    }

    /// `leds.get`: the panel LEDs as the emulator holds them now, read without
    /// consuming them from the UI.
    pub(super) fn rpc_leds(&mut self) -> RpcResult {
        self.with_runtime(|r| {
            let (led_revision, leds, rgb) = r.current_leds();
            Ok(json!({"led_revision": led_revision, "leds": leds, "rgb": rgb}))
        })
    }

    pub(super) fn rpc_pcm_tap(&mut self, p: &Params) -> RpcResult {
        let action = p.opt_str("action")?.unwrap_or("report");
        self.with_runtime(|r| {
            if !r.can_capture_pcm() {
                return Err(RpcError::new(
                    code::AUDIO_UNAVAILABLE,
                    "no native audio session",
                ));
            }
            match action {
                "start" => {
                    r.observe_pcm(false);
                    Ok(json!({"started": true}))
                }
                "report" => {
                    r.sync_audio();
                    let tap = r
                        .pcm_tap()
                        .ok_or_else(|| RpcError::bad_params("pcm.tap was not started"))?;
                    Ok(json!({
                        "samples": tap.count, "seconds": tap.seconds(),
                        "rms": tap.rms(), "peak": tap.peak,
                        "nonzero": tap.nonzero, "non_finite": tap.non_finite,
                        "sha256": tap.sha256_hex(),
                        "window_rms": tap.window_rms,
                    }))
                }
                "capture" => {
                    let path = p.str("path")?;
                    r.sync_audio();
                    r.capture_pcm(Path::new(path))
                        .map(|()| json!({"capturing": path}))
                        .map_err(RpcError::io)
                }
                "capture_stop" => r
                    .stop_pcm_capture()
                    .map(|()| json!({"capturing": null}))
                    .map_err(RpcError::io),
                _ => Err(RpcError::bad_params(
                    "action is start, report, capture or capture_stop",
                )),
            }
        })
    }
}

#[cfg(test)]
mod tests;
