//! The exchanges of a real peer CPU's mailbox, written to a file as `periph::peer_wire::Exchange` lines (`DIGI_PEER_WIRE_LOG`). The link
//! model's answers are compared with them by `periph/tests/peer_wire_replay.rs`.

use std::io::Write;

use machine::Board;
use periph::peer_wire::Recorder;

pub(crate) struct PeerWireLog {
    out: std::io::BufWriter<std::fs::File>,
    recorder: Recorder,
    /// The mailbox's byte offset in the peer window (`[adapter.peer_audio] peer_mailbox`).
    base: u32,
}

impl PeerWireLog {
    pub(crate) fn create(path: &std::path::Path, base: u32) -> Result<Self, String> {
        let file = std::fs::File::create(path)
            .map_err(|e| format!("DIGI_PEER_WIRE_LOG {}: {e}", path.display()))?;
        Ok(Self {
            out: std::io::BufWriter::new(file),
            recorder: Recorder::default(),
            base,
        })
    }

    /// Before the peer runs a slice.
    pub(crate) fn before(&mut self, board: &mut Board) {
        self.recorder.before(&board.peer_wire_window(self.base));
    }

    /// After the slice: the exchange the peer answered in it, written. Flushed at once: a run is stopped by its caller, not ended.
    pub(crate) fn after(&mut self, board: &mut Board) {
        if let Some(exchange) = self.recorder.after(&board.peer_wire_window(self.base)) {
            let _ = writeln!(self.out, "{}", exchange.to_line()).and_then(|()| self.out.flush());
        }
    }
}
