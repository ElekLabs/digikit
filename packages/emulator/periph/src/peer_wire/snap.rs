//! The model's run state in a snapshot (section `PEW1`): what a ready state restored later must answer the same way.

use super::model::PeerWireModel;
use super::pool::State;
use crate::snap::{Reader, Result, Writer};

impl PeerWireModel {
    pub fn snap_save(&self, w: &mut Writer) {
        w.tag("PEW1");
        w.bool(self.booted);
        for t in &self.types {
            w.bool(t.active);
            w.bool(t.silent);
            for v in [
                t.kit,
                t.staged_generation,
                t.staged_words,
                t.pool_offset,
                t.pool_entries,
                t.keep_offset,
                t.keep_entries,
            ] {
                w.u32(v);
            }
            for half in t.header {
                w.u16(half);
            }
        }
        for e in &self.pool.entries {
            w.u8(e.state as u8);
            for v in [e.start, e.frames, e.written, e.rate, e.epoch] {
                w.u32(v);
            }
        }
        w.u32(self.pool.order.len() as u32);
        for id in &self.pool.order {
            w.u16(*id);
        }
        w.u32(self.pool.pending());
        w.u32(self.pool.releasing());
        self.renderer.snap_save(w);
    }

    pub fn snap_load(&mut self, r: &mut Reader) -> Result<()> {
        r.tag("PEW1")?;
        self.booted = r.bool()?;
        for t in &mut self.types {
            t.active = r.bool()?;
            t.silent = r.bool()?;
            for v in [
                &mut t.kit,
                &mut t.staged_generation,
                &mut t.staged_words,
                &mut t.pool_offset,
                &mut t.pool_entries,
                &mut t.keep_offset,
                &mut t.keep_entries,
            ] {
                *v = r.u32()?;
            }
            for half in &mut t.header {
                *half = r.u16()?;
            }
        }
        for e in &mut self.pool.entries {
            e.state = match r.u8()? {
                0 => State::Free,
                1 => State::Loading,
                2 => State::Published,
                3 => State::Clearing,
                n => return Err(format!("snapshot pool entry state {n}")),
            };
            for v in [
                &mut e.start,
                &mut e.frames,
                &mut e.written,
                &mut e.rate,
                &mut e.epoch,
            ] {
                *v = r.u32()?;
            }
        }
        let n = r.u32()? as usize;
        if n > self.pool.entries.len() {
            return Err("snapshot pool order is longer than the pool".into());
        }
        self.pool.order = (0..n).map(|_| r.u16()).collect::<Result<_>>()?;
        let (pending, releasing) = (r.u32()?, r.u32()?);
        self.pool.restore_marks(pending, releasing);
        self.renderer.snap_load(r)
    }
}
