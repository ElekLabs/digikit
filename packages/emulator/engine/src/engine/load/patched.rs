//! Loading a patched image: the store's entry of its ready state, and the load that restores or boots it.

use super::*;
use crate::card_snapshot_key;

/// One entry of the snapshot store, as the ColdFire-only load reads it.
struct StoreEntry {
    path: PathBuf,
    store: Arc<dyn PairStore>,
}

impl BootCache for StoreEntry {
    fn path(&self) -> &Path {
        &self.path
    }

    fn exists(&self) -> bool {
        self.path.is_file()
    }

    fn used(&self) {
        self.store.used(&self.path);
    }

    fn read(&self) -> std::io::Result<Vec<u8>> {
        std::fs::read(&self.path)
    }
}

impl Engine {
    /// First load of a known firmware, as the webview does it, then hand the host what it installed.
    pub(in crate::engine) fn load_stock_settled(
        &mut self,
        host: &mut dyn LoadHost,
        bytes: Vec<u8>,
        card: Option<PathBuf>,
        new: Analysis,
        report: &mut Value,
        start: Start,
    ) -> EngineResult<()> {
        let synced = Self::card_synced(host, card.as_deref());
        let loaded = self.load_stock(bytes, card, new, report, start, synced);
        self.settle_load(host);
        loaded
    }

    /// The running firmware has the same MAIN as `new` or `new`'s MAIN is the base's: rebuild from the base (snapshot restore with
    /// audio) and re-apply the DSP difference; then hand the host what it installed.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::engine) fn load_stock_over_settled(
        &mut self,
        host: &mut dyn LoadHost,
        base_bytes: Vec<u8>,
        bytes: Vec<u8>,
        card: Option<PathBuf>,
        new: Analysis,
        base_analysis: Option<Analysis>,
        report: &mut Value,
        start: Start,
    ) -> EngineResult<()> {
        let synced = Self::card_synced(host, card.as_deref());
        let loaded = self.load_stock_over(
            base_bytes,
            bytes,
            card,
            new,
            base_analysis,
            report,
            start,
            synced,
        );
        self.settle_load(host);
        loaded
    }

    /// A MAIN the profile does not know: boot the patched build of `base_sha`. With coupled audio inputs for the base, the ColdFire and
    /// the DSP boot together (or the cached pair is restored); otherwise ColdFire only, from the snapshot cache when there is one and
    /// otherwise cold, saving the cache once it is ready. The ticket of the boot that answers the request, when one started.
    #[allow(clippy::too_many_arguments)]
    pub fn load_patched(
        &mut self,
        host: &mut dyn LoadHost,
        bytes: Vec<u8>,
        card: Option<PathBuf>,
        new: Analysis,
        base_sha: String,
        base_bytes: Option<Vec<u8>>,
        report: &mut Value,
        start: Start,
        initial_buttons: Option<&[(u8, bool)]>,
        import: Option<&ImportPair>,
    ) -> EngineResult<Option<Ticket>> {
        self.begin_patched_load();
        let main_sha = new
            .main_sha256()
            .ok_or_else(|| EngineError::rejected("the firmware has no MAIN section"))?
            .to_string();
        // The ColdFire-only ready state holds the runtime's picture of the card (its store header and table), so it belongs to
        // the card it booted on: a state restored onto another card would write that picture back.
        let relax_env = std::env::var_os("DIGI_COLD_RELAX_FS").is_some();
        let card_key = card_snapshot_key(card.as_deref(), relax_env);
        // the ready state holds the guest as the DSP side answered it, so each stand-in has its own
        let mode = self.load_options().dsp_mode().snapshot_suffix();
        let format = self.store.format();
        let cache = StoreEntry {
            path: self
                .store
                .root()
                .join(format!("{main_sha}{card_key}-f{format}{mode}.snap")),
            store: self.store.clone(),
        };
        // With coupled audio inputs for the base: boot the ColdFire and the DSP together (or restore the cached pair).
        match self.load_patched_coupled(
            host,
            &bytes,
            &card,
            &new,
            &base_sha,
            &base_bytes,
            report,
            start,
            initial_buttons,
            import,
        )? {
            #[cfg(feature = "sharc")]
            CoupledLoad::Done => return Ok(None),
            #[cfg(feature = "sharc")]
            CoupledLoad::Started(ticket) => return Ok(Some(ticket)),
            CoupledLoad::Unavailable(why) => {
                if initial_buttons.is_some() {
                    return Err(EngineError::rejected(format!(
                        "initial_buttons needs coupled cold boot: {why}"
                    )));
                }
                report["coupled_note"] = why.into();
            }
        }
        let synced = Self::card_synced(host, card.as_deref());
        let started = self.load_patched_cold(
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
        self.settle_load(host);
        started
    }
}
