//! A DSPI2 peer that answers as a healthy DSP without running one (`dsp: 'link'`).
//!
//! The DSP's reply is almost a constant record. Of its 2,748 bytes the ColdFire acts on a few fields, and every one of
//! them is a function of the frame number or of the chunks the ColdFire sent: the cycle word (health page), the
//! diagnostic heartbeat (the runtime's stall watch), and the acknowledgement of the code channel (`dl_send` finishes
//! when the DSP has taken every chunk). The peer builds exactly those and leaves the rest zero ([`Record`]).
//!
//! What it does not model: DSP code never runs (a module whose DSP code crashes or hangs passes), the audio rows and
//! effect buses stay zero, the stats pages of window 3 are never produced, and the diagnostic registers (words 3 to 28
//! of the block) are zero. The cycle word is a fixed figure, so a load measurement means nothing in this mode.

use crate::dsp_frame::{DIAG_HEARTBEAT, DIAG_MAGIC, DIAG_WORDS, Record};
use crate::dsp_shadow::{DspShadow, WindowBases};
use crate::dspi::Peer;
use crate::link_chunk::{Chunk, Tail};
use crate::link_receiver::{Ack, Receiver, Windows};
use crate::snap::{Reader, Writer};
use std::collections::VecDeque;

/// Frames between the DSP taking a chunk and the ColdFire seeing the acknowledgement: the chunk of frame k is acknowledged in the
/// reply of frame k + 2 (measured against the SHARC+ peer, `link_shadow`: every transfer of a project reload).
const ACK_LAG: usize = 2;
/// The idle block of the stock DSP in cycles, three blocks of a period (`docs/findings/125-dsp-cycle-counter-consumers.md`).
const IDLE_CYCLES: [u32; 3] = [0x0005_160a, 0x0005_160a, 0x0005_1754];

/// What the device file gives (`[digikit] dsp_area_bytes`, `dsp_tail_off`, `dsp_tail_words`) and what the image linked (the row
/// counts of windows 1 and 2, the patch record's, and where the windows sit in the DSP's memory).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkGeometry {
    pub tail: Tail,
    pub area_bytes: u32,
    pub window_rows: [u32; 2],
    pub bases: WindowBases,
}

pub struct LinkPeer {
    tail: Tail,
    windows: Windows,
    receiver: Receiver,
    /// The words the DSP would hold from the chunks it took.
    shadow: DspShadow,
    /// What the DSP wrote into its records of the last `ACK_LAG` blocks, oldest first.
    pending: VecDeque<Option<Ack>>,
    frames: u64,
}

impl LinkPeer {
    pub fn new(geometry: LinkGeometry) -> Self {
        Self {
            tail: geometry.tail,
            windows: Windows {
                area_words: geometry.area_bytes / 4,
                rows: geometry.window_rows,
            },
            receiver: Receiver::default(),
            shadow: DspShadow::new(geometry.bases),
            pending: VecDeque::from(vec![None; ACK_LAG]),
            frames: 0,
        }
    }

    /// The frame `chunk` rode in is the one the DSP handled; its record goes out `ACK_LAG` frames later.
    fn record(&mut self, chunk: Option<Chunk>, tx: &[u8]) -> Record {
        self.frames += 1;
        if self.receiver.take(chunk, self.tail, self.windows)
            && let Some(c) = chunk
        {
            self.shadow
                .write(c.window, c.off, &c.payload(tx, self.tail));
        }
        self.pending.push_back(self.receiver.ack());
        let ack = self.pending.pop_front().flatten();
        let mut record = Record::new();
        record.set_cycle_delta(IDLE_CYCLES[(self.frames % IDLE_CYCLES.len() as u64) as usize]);
        // a healthy DSP: the block counter runs, no fault in any other word
        record.set_diag(0, DIAG_MAGIC | (DIAG_WORDS as u32) << 16);
        record.set_diag(DIAG_HEARTBEAT, self.frames as u32);
        if let Some(a) = ack {
            record.set_ack(a.cum, a.xid, a.status, a.nerr);
        }
        record
    }
}

impl Peer for LinkPeer {
    fn exchange(&mut self, tx: &[u8]) -> Vec<u8> {
        let chunk = Chunk::parse(tx, self.tail);
        let reply = self.record(chunk, tx).into_bytes();
        // Internal invariant, not the check: the one owner of the refusal is the load (`firmware_patched.rs`, `Plan::dsp_wire_widened`), which
        // every route into link mode passes. A longer frame here means a route skipped it, and zeros would differ from the DSP's without a trace.
        assert_eq!(
            tx.len(),
            reply.len(),
            "dsp link: a frame of {} bytes, the responder answers {}: the image widens the DSPI2 wire; run it with `dsp: 'sharc'`",
            tx.len(),
            reply.len()
        );
        reply
    }

    fn peek_dsp(&self, addr: u32, len: usize) -> Option<Vec<Option<u8>>> {
        Some(self.shadow.read(addr, len))
    }

    fn snap_state(&self) -> Option<Vec<u8>> {
        let mut w = Writer::new();
        w.u64(self.frames);
        save_ack(&mut w, self.receiver.state());
        for ack in &self.pending {
            w.bool(ack.is_some());
            save_ack(&mut w, ack.unwrap_or_default());
        }
        self.shadow.save(&mut w);
        Some(w.buf)
    }

    fn snap_restore(&mut self, state: &[u8]) -> Result<(), String> {
        let mut r = Reader::new(state);
        self.frames = r.u64()?;
        self.receiver.restore(load_ack(&mut r)?);
        for slot in &mut self.pending {
            let some = r.bool()?;
            let ack = load_ack(&mut r)?;
            *slot = some.then_some(ack);
        }
        self.shadow.load(&mut r)?;
        if !r.is_empty() {
            return Err("link peer state has trailing bytes".into());
        }
        Ok(())
    }
}

fn save_ack(w: &mut Writer, ack: Ack) {
    for v in [ack.xid, ack.cum, ack.status, ack.nerr] {
        w.u32(v);
    }
}

fn load_ack(r: &mut Reader) -> Result<Ack, String> {
    Ok(Ack {
        xid: r.u32()?,
        cum: r.u32()?,
        status: r.u32()?,
        nerr: r.u32()?,
    })
}

#[cfg(test)]
mod tests;
