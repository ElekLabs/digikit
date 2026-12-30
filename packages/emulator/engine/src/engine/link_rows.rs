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
    /// places, the wire extension).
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
            (DspMode::Link, Some(image)) => {
                runtime.enable_link_dsp(image.window_rows, image.wire_extra, image.bases)
            }
            _ => runtime.enable_zero_dsp_timing(),
        }
    }

    /// What a `dsp: 'link'` load needs from its image; `None` in the other modes. The responder answers the wire extensions that
    /// `sample_pool_ack::plan_extra` knows and no others: an image that widens the wire in any other way is refused.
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
        let wire_extra = elektron_native_boot::sample_pool_ack::plan_extra(
            image
                .wire_extensions
                .iter()
                .map(|e| (e.site.as_str(), e.wire_bytes)),
        )
        .map_err(|site| {
            EngineError::rejected(format!(
                "dsp link: the image widens the DSPI2 wire at {site}, an extension the link responder does not answer \
                 (it answers the sample pool's 16-byte reply, 0xabc to 0xacc); run this image with `dsp: 'sharc'`"
            ))
        })?;
        Ok(Some(LinkImage {
            window_rows: image.window_rows,
            wire_extra,
            bases: image.bases,
        }))
    }
}

/// What the link responder takes from an image.
#[derive(Clone, Copy, Debug)]
pub(super) struct LinkImage {
    /// The row counts of the code channel's windows 1 and 2.
    pub(super) window_rows: [u32; 2],
    /// The bytes the image's plan adds to the stock reply record, all of which the responder answers.
    pub(super) wire_extra: usize,
    /// Where those windows sit in the DSP's memory, for the words the ColdFire writes there.
    pub(super) bases: elektron_native_boot::WindowBases,
}
