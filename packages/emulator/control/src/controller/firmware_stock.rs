//! Loading a stock image: the plumbing around the engine's cold and over-the-running loads.

use super::*;

impl Controller {
    /// First load of a known firmware, as the webview does it.
    pub(super) fn load_stock(
        &mut self,
        bytes: Vec<u8>,
        card: Option<PathBuf>,
        new: Analysis,
        report: &mut Value,
        start: Start,
    ) -> Result<bool, RpcError> {
        let synced = self.card_synced(card.as_deref());
        let loaded = self
            .engine
            .load_stock(bytes, card, new, report, start, synced);
        self.settle_load();
        loaded.map(|()| false).map_err(Into::into)
    }

    /// The running firmware has the same MAIN as `new` or `new`'s MAIN is the
    /// base's: rebuild from the base (snapshot restore with audio) and
    /// re-apply the DSP difference.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn load_stock_over(
        &mut self,
        base_bytes: Vec<u8>,
        bytes: Vec<u8>,
        card: Option<PathBuf>,
        new: Analysis,
        base_analysis: Option<Analysis>,
        report: &mut Value,
        start: Start,
    ) -> Result<bool, RpcError> {
        let synced = self.card_synced(card.as_deref());
        let loaded = self.engine.load_stock_over(
            base_bytes,
            bytes,
            card,
            new,
            base_analysis,
            report,
            start,
            synced,
        );
        self.settle_load();
        loaded.map(|()| false).map_err(Into::into)
    }
}
