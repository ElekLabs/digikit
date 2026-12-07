//! Loading a patched image: the store's entry of its ready state, and the engine call that restores or boots it.

use super::*;

/// One entry of the snapshot store, as the engine reads it.
struct StoreEntry(PathBuf);

impl engine::BootCache for StoreEntry {
    fn path(&self) -> &Path {
        &self.0
    }

    fn exists(&self) -> bool {
        self.0.is_file()
    }

    fn used(&self) {
        SnapshotStore::used(&self.0);
    }

    fn read(&self) -> std::io::Result<Vec<u8>> {
        std::fs::read(&self.0)
    }
}

impl Controller {
    /// A MAIN the profile does not know: boot the patched build of
    /// `base_sha` (ColdFire only), from the snapshot cache when there is one
    /// and otherwise cold, saving the cache once it is ready.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn load_patched(
        &mut self,
        bytes: Vec<u8>,
        card: Option<PathBuf>,
        new: Analysis,
        base_sha: String,
        base_bytes: Option<Vec<u8>>,
        report: &mut Value,
        start: Start,
        initial_buttons: Option<&[(u8, bool)]>,
        reply: &RpcReply,
    ) -> Result<bool, RpcError> {
        self.engine.begin_patched_load();
        let rejected = |m: String| RpcError::new(code::FIRMWARE_REJECTED, m);
        let main_sha = new
            .main_sha256()
            .ok_or_else(|| rejected("the firmware has no MAIN section".into()))?
            .to_string();
        // The ColdFire-only ready state holds the runtime's picture of the card (its store header and table), so it belongs to
        // the card it booted on: a state restored onto another card would write that picture back.
        let relax_env = std::env::var_os("DIGI_COLD_RELAX_FS").is_some();
        let card_key = card_snapshot_key(card.as_deref(), relax_env);
        let zero = self.engine.load_options().zero();
        let mode = if zero { "-zero" } else { "" };
        let cache = StoreEntry(self.snapshot_root().join(format!(
            "{main_sha}{card_key}-f{SNAPSHOT_FORMAT}{mode}.snap"
        )));
        // With coupled audio inputs for the base: boot the ColdFire and the
        // DSP together (or restore the cached pair).
        match self.load_patched_coupled(
            &bytes,
            &card,
            &new,
            &base_sha,
            &base_bytes,
            report,
            start,
            initial_buttons,
            reply,
        )? {
            #[cfg(feature = "sharc")]
            CoupledLoad::Done => return Ok(false),
            #[cfg(feature = "sharc")]
            CoupledLoad::Started => return Ok(true),
            CoupledLoad::Unavailable(why) => {
                if initial_buttons.is_some() {
                    return Err(rejected(format!(
                        "initial_buttons needs coupled cold boot: {why}"
                    )));
                }
                report["coupled_note"] = why.into();
            }
        }
        let synced = self.card_synced(card.as_deref());
        let started = self.engine.load_patched_cold(
            ColdFireLoad {
                bytes,
                card,
                new,
                base_sha,
                base_bytes,
                start,
                cache: Some(&cache),
                relax_env,
                synced,
            },
            report,
        );
        self.settle_load();
        match started? {
            Some(ticket) => {
                self.replies.insert(ticket, reply.clone());
                Ok(true)
            }
            None => Ok(false),
        }
    }
}
