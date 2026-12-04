//! What the guest shows: the framebuffer, the LEDs and the PCM tap.

use std::path::Path;

use super::*;

/// The PCM tap's figures of the audio since it started.
pub(crate) struct PcmReport {
    pub(crate) samples: u64,
    pub(crate) seconds: f64,
    pub(crate) rms: f64,
    pub(crate) peak: f32,
    pub(crate) nonzero: u64,
    pub(crate) non_finite: u64,
    pub(crate) sha256: String,
    pub(crate) window_rms: Value,
}

impl Engine {
    /// The frame (or the intro frame): its revision and bytes.
    pub(crate) fn frame(&mut self, intro: bool) -> EngineResult<(u64, Vec<u8>)> {
        self.with_runtime(|r| {
            if intro {
                r.intro_frame()
            } else {
                r.current_frame()
            }
            .map(|(revision, bytes)| (revision, bytes.to_vec()))
            .ok_or_else(|| EngineError::guest_fault("no frame yet"))
        })
    }

    /// The panel LEDs as the emulator holds them now, read without consuming them from the UI.
    pub(crate) fn leds(&mut self) -> EngineResult<(u32, String, Option<String>)> {
        self.with_runtime(|r| Ok(r.current_leds()))
    }

    fn with_pcm<T>(
        &mut self,
        action: impl FnOnce(&mut Runtime) -> EngineResult<T>,
    ) -> EngineResult<T> {
        self.with_runtime(|r| {
            if !r.can_capture_pcm() {
                return Err(EngineError::new(
                    ErrorKind::AudioUnavailable,
                    "no native audio session",
                ));
            }
            action(r)
        })
    }

    /// Whether a PCM tap can run: a runtime with a native audio session.
    pub(crate) fn pcm_check(&mut self) -> EngineResult<()> {
        self.with_pcm(|_| Ok(()))
    }

    pub(crate) fn pcm_start(&mut self) -> EngineResult<()> {
        self.with_pcm(|r| {
            r.observe_pcm(false);
            Ok(())
        })
    }

    pub(crate) fn pcm_report(&mut self) -> EngineResult<PcmReport> {
        self.with_pcm(|r| {
            r.sync_audio();
            let tap = r
                .pcm_tap()
                .ok_or_else(|| EngineError::bad_params("pcm.tap was not started"))?;
            Ok(PcmReport {
                samples: tap.count,
                seconds: tap.seconds(),
                rms: tap.rms(),
                peak: tap.peak,
                nonzero: tap.nonzero,
                non_finite: tap.non_finite,
                sha256: tap.sha256_hex(),
                window_rms: json!(tap.window_rms),
            })
        })
    }

    pub(crate) fn pcm_capture(&mut self, path: &Path) -> EngineResult<()> {
        self.with_pcm(|r| {
            r.sync_audio();
            r.capture_pcm(path).map_err(EngineError::io)
        })
    }

    pub(crate) fn pcm_capture_stop(&mut self) -> EngineResult<()> {
        self.with_pcm(|r| r.stop_pcm_capture().map_err(EngineError::io))
    }
}
