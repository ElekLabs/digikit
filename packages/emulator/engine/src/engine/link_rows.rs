//! The link responder's inputs from an image: the row counts of the DSP code channel's windows.

use super::*;

impl Engine {
    /// The row counts of the code channel's windows 1 and 2 of the patched image `bytes`: `runtime_patch::dsp_window_rows` from the
    /// modules the image names, with the stock image `base` (or the one in `firmware/` with this digest).
    pub(super) fn dsp_link_image(
        &self,
        bytes: &[u8],
        base: Option<&[u8]>,
        base_sha: &str,
    ) -> Result<runtime_patch::DspLinkImage, String> {
        let root = runtime_patch::find_root(self.paths().repo_root.as_deref())?;
        let stock = base
            .map(<[u8]>::to_vec)
            .or_else(|| runtime_patch::find_stock(&root, base_sha))
            .ok_or_else(|| format!("the stock image {base_sha} is not in firmware/"))?;
        runtime_patch::dsp_window_rows(&root, &stock, bytes)
    }

    /// The stand-in for the DSP a load enables on its runtime, before guest execution or a snapshot restore: the zero peer's
    /// timing, or the link responder with the windows `link_window_rows` read from the image.
    pub(super) fn enable_dsp_stand_in(
        &self,
        runtime: &mut Runtime,
        mode: DspMode,
        link_image: Option<runtime_patch::DspLinkImage>,
    ) -> Result<(), String> {
        match (mode, link_image) {
            (DspMode::Link, Some(image)) => runtime.enable_link_dsp(image.window_rows, image.bases),
            _ => runtime.enable_zero_dsp_timing(),
        }
    }

    /// The window rows a `dsp: 'link'` load needs from its image; `None` in the other modes. The link responder gives no answer to
    /// the sample pool's widened wire, so an image that widens it is refused.
    pub(super) fn link_window_rows(
        &self,
        mode: DspMode,
        bytes: &[u8],
        base: Option<&[u8]>,
        base_sha: &str,
    ) -> EngineResult<Option<runtime_patch::DspLinkImage>> {
        if mode != DspMode::Link {
            return Ok(None);
        }
        let image = self
            .dsp_link_image(bytes, base, base_sha)
            .map_err(EngineError::rejected)?;
        if image.wire_widened {
            return Err(EngineError::rejected(
                "dsp link: the image widens the DSPI2 wire (the sample pool's 16-byte reply extension, 0xabc to 0xacc); \
                 the extension is the DSP's own answer and the link responder gives none: run this image with `dsp: 'sharc'`",
            ));
        }
        Ok(Some(image))
    }
}
