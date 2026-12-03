//! A snapshot pair that comes from outside the store (`firmware.load {resume_pair}`): the desktop workspace keeps its pair in its
//! own folder, and the store is a cache the load fills from it.

use super::{MARKER, RESUME_KEY, SNAPSHOT, marker_bytes};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const DSP_SNAPSHOT: &str = "digi-audio-m5.snap.dsp";

/// A pair a host offers to a load. It resumes only a boot on the firmware (`main`) and the core it was saved on.
#[derive(Debug, Clone)]
pub(in crate::controller) struct ImportPair {
    pub(in crate::controller) token: String,
    pub(in crate::controller) main: String,
    pub(in crate::controller) core: String,
    /// The ColdFire snapshot and the DSP state, as plain files.
    pub(in crate::controller) snap: PathBuf,
    pub(in crate::controller) dsp: PathBuf,
}

/// The token of a saved pair: the first 32 hex of sha256 over the ColdFire bytes, then the DSP bytes.
pub(in crate::controller) fn pair_token(cf: &[u8], dsp: &[u8]) -> String {
    let digest = format!(
        "{:x}",
        Sha256::new().chain_update(cf).chain_update(dsp).finalize()
    );
    digest[..32].to_string()
}

impl ImportPair {
    /// Put the pair into the store under the key of this load. The refusal is the reason to report: `firmware` (another MAIN),
    /// `core` (another SHARC core), `token` (the files are not the pair the token names) or `card` (nothing to name the pair by).
    ///
    /// The card's `resume.key` is written first, because the key hashes it.
    pub(super) fn admit(
        &self,
        root: &Path,
        card: Option<&Path>,
        (main, core): (&str, &str),
        key: &impl Fn() -> Result<String, String>,
    ) -> Result<(), &'static str> {
        if self.main != main {
            return Err("firmware");
        }
        if self.core != core {
            return Err("core");
        }
        let (Ok(cf), Ok(dsp)) = (std::fs::read(&self.snap), std::fs::read(&self.dsp)) else {
            return Err("token");
        };
        if pair_token(&cf, &dsp) != self.token {
            return Err("token");
        }
        let card = card.ok_or("card")?;
        std::fs::write(card.with_file_name(RESUME_KEY), &self.token).map_err(|_| "card")?;
        let pair = root.join(key().map_err(|_| "card")?);
        let ready = |dir: &Path| dir.join(SNAPSHOT).is_file();
        if ready(&pair) {
            return Ok(());
        }
        let tmp = root.join(crate::controller::pair_staging_name("import"));
        let staged = std::fs::create_dir_all(&tmp).and_then(|()| {
            std::fs::write(tmp.join(DSP_SNAPSHOT), &dsp)?;
            std::fs::write(tmp.join(MARKER), marker_bytes(&self.token, main, core))?;
            // the snapshot marks the pair complete
            std::fs::write(tmp.join(SNAPSHOT), &cf)
        });
        if staged.is_err() {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err("card");
        }
        crate::controller::publish_pair(&tmp, &pair).map_err(|_| "card")?;
        Ok(())
    }
}
