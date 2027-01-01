//! The link responder's inputs from an image: the row counts and places of the DSP code channel's windows and the wire extension.

use super::*;
use crate::stored_files::StoredFiles;

mod entry;

impl Engine {
    /// The row counts of the code channel's windows 1 and 2 of the patched image `bytes`: `runtime_patch::dsp_window_rows` from the
    /// modules the image names, with the stock image `base` (or the one in `firmware/` with this digest).
    ///
    /// The answer is kept in the snapshot store (the apply that makes it packs the whole patch). The rows are a property of the
    /// image's bytes, they were read when the modules on disk built exactly this image, and the entry's name holds the identity of
    /// the code that read them.
    pub(super) fn dsp_link_image(
        &self,
        bytes: &[u8],
        base: Option<&[u8]>,
        base_sha: &str,
    ) -> Result<runtime_patch::DspLinkImage, String> {
        let files = StoredFiles::new(self.store.clone());
        let name = entry::name(&firmware::sha256_hex(bytes));
        if let Some(image) = files.read(&name).and_then(|data| entry::decode(&data)) {
            files.used(&name);
            return Ok(image);
        }
        let root = runtime_patch::find_root(self.paths().repo_root.as_deref())?;
        let stock = base
            .map(<[u8]>::to_vec)
            .or_else(|| runtime_patch::find_stock(&root, base_sha))
            .ok_or_else(|| format!("the stock image {base_sha} is not in firmware/"))?;
        let image = runtime_patch::dsp_window_rows(&root, &stock, bytes)?;
        if let Err(e) = files.publish(&name, &entry::encode(&image)) {
            eprintln!("dsp link: the window rows are not kept: {e}");
        }
        Ok(image)
    }

    /// The stand-in for the DSP a load enables on its runtime, before guest execution or a snapshot restore: on a peer-CPU device the
    /// responder with frames (`zero`, or `link` with the receiver's mailbox answered); otherwise the zero peer's timing, or the link responder with what `link_image` read from the image (the windows' row counts and
    /// places).
    pub(super) fn enable_dsp_stand_in(
        &self,
        runtime: &mut Runtime,
        mode: DspMode,
        link: Option<LinkImage>,
    ) -> Result<(), String> {
        if runtime.has_peer_cpu() {
            // a device whose DSP is a peer CPU: its stand-in is the responder with frames, whatever the image
            return runtime.use_peer_stand_in(mode);
        }
        match (mode, link) {
            (DspMode::Link, Some(image)) => runtime.enable_link_dsp(image.window_rows, image.bases),
            _ => runtime.enable_zero_dsp_timing(),
        }
    }

    /// What a `dsp: 'link'` load needs from its image; `None` in the other modes.
    pub(super) fn link_window_rows(
        &self,
        mode: DspMode,
        bytes: &[u8],
        base: Option<&[u8]>,
        base_sha: &str,
    ) -> EngineResult<Option<LinkImage>> {
        if mode != DspMode::Link {
            return Ok(None);
        }
        let image = self
            .dsp_link_image(bytes, base, base_sha)
            .map_err(EngineError::rejected)?;
        Ok(Some(LinkImage {
            window_rows: image.window_rows,
            bases: image.bases,
        }))
    }
}

/// What the link responder takes from an image.
#[derive(Clone, Copy, Debug)]
pub(super) struct LinkImage {
    /// The row counts of the code channel's windows 1 and 2.
    pub(super) window_rows: [u32; 2],
    /// Where those windows sit in the DSP's memory, for the words the ColdFire writes there.
    pub(super) bases: elektron_native_boot::WindowBases,
}
