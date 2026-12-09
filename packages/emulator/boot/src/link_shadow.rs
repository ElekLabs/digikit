//! The fidelity proof of the DSP link responder: a real DSP peer and a [`LinkPeer`] answer the same frames, and every
//! byte of every reply is compared. `DIGI_LINK_SHADOW=<dir>` wraps the SHARC+ peer of a coupled session; the run writes
//! `<dir>/shadow-<pid>-<n>.json` (the differing offsets) and `<dir>/shadow-<pid>-<n>.dkls`, the frames in a form that
//! [`replay`] (the `link_replay` example) feeds to a fresh `LinkPeer` in seconds, so the comparison reruns without a DSP.
//!
//! `.dkls`: `DKLS2\0\0\0`, then `u32` tail offset, tail words, area bytes, rows of window 1, rows of window 2; per frame `u32 n`, `n` x (`u16` offset, `u8` byte)
//! for the bytes of the real reply that changed since the previous reply, then `u8 1` and the tail (`tail words` x 4 bytes)
//! when the tail of the frame is not zero, else `u8 0`.

use crate::link_probe::Probe;
use periph::dsp_frame::ACK_OFF;
use periph::dspi::{FRAME_BYTES, Peer};
use periph::link_chunk::Chunk;
use periph::link_chunk::Tail;
use periph::link_peer::{LinkGeometry, LinkPeer};
use serde_json::json;
use std::{
    collections::BTreeMap,
    fs::File,
    io::{BufWriter, Read, Write},
    path::{Path, PathBuf},
};

const MAGIC: &[u8; 8] = b"DKLS2\0\0\0";

/// The byte offsets where two replies differed, with the first frame, the count and the values of the first.
#[derive(Default)]
pub struct Differences {
    frames: u64,
    by_offset: BTreeMap<usize, Seen>,
}

struct Seen {
    first_frame: u64,
    count: u64,
    real: u8,
    link: u8,
}

impl Differences {
    /// Compare one pair of replies. `ack_known`: the responder has seen the start of a transfer, so its acknowledgement slot can
    /// be compared; before that the real DSP still holds the transfer a restored session carried over (its cum and xid), which no
    /// responder that starts with the session could know.
    pub fn compare(&mut self, real: &[u8], link: &[u8], ack_known: bool) {
        self.frames += 1;
        for (off, (a, b)) in real.iter().zip(link).enumerate() {
            let carried_over = !ack_known && (ACK_OFF..ACK_OFF + 8).contains(&off);
            if a != b && !carried_over {
                let frame = self.frames;
                let seen = self.by_offset.entry(off).or_insert(Seen {
                    first_frame: frame,
                    count: 0,
                    real: *a,
                    link: *b,
                });
                seen.count += 1;
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.by_offset.is_empty()
    }

    pub fn report(&self) -> serde_json::Value {
        let offsets: Vec<_> = self
            .by_offset
            .iter()
            .map(|(off, s)| {
                json!({
                    "offset": format!("{off:#x}"),
                    "frames_differing": s.count,
                    "first_frame": s.first_frame,
                    "real_first": format!("{:#04x}", s.real),
                    "link_first": format!("{:#04x}", s.link),
                })
            })
            .collect();
        let ack_slot = self
            .by_offset
            .keys()
            .filter(|off| (ACK_OFF..ACK_OFF + 12).contains(*off))
            .count();
        json!({
            "frames": self.frames,
            "differing_offsets": offsets.len(),
            "ack_slot_differing_offsets": ack_slot,
            "offsets": offsets,
        })
    }
}

struct Stream {
    out: BufWriter<File>,
    last: Vec<u8>,
    tail: Tail,
}

impl Stream {
    fn frame(&mut self, tx: &[u8], rx: &[u8]) {
        let changed: Vec<usize> = (0..rx.len()).filter(|&i| rx[i] != self.last[i]).collect();
        let mut buf = Vec::with_capacity(8 + 3 * changed.len());
        buf.extend_from_slice(&(changed.len() as u32).to_le_bytes());
        for &i in &changed {
            buf.extend_from_slice(&(i as u16).to_le_bytes());
            buf.push(rx[i]);
        }
        let tail = &tx[self.tail.off..self.tail.off + 4 * self.tail.words];
        if tail.iter().any(|b| *b != 0) {
            buf.push(1);
            buf.extend_from_slice(tail);
        } else {
            buf.push(0);
        }
        let _ = self.out.write_all(&buf);
        self.last.copy_from_slice(rx);
    }
}

/// The shadow compares the acknowledgement slot from the first transfer start (idx 0) on.
struct Sync {
    tail: Tail,
    known: bool,
}

impl Sync {
    fn see(&mut self, tx: &[u8]) {
        if let Some(c) = Chunk::parse(tx, self.tail) {
            self.known |= c.idx == 0 && !c.end;
        }
    }
}

pub struct ShadowPeer {
    real: Box<dyn Peer>,
    link: LinkPeer,
    sync: Sync,
    diffs: Differences,
    stream: Stream,
    /// The refusal cases (`DIGI_LINK_SHADOW_PROBE`), when asked.
    probe: Option<Probe>,
    report_path: PathBuf,
    /// Frames of another length than the stock record (an image that widens the wire): passed to the DSP, not compared.
    uncompared: u64,
}

impl Peer for ShadowPeer {
    fn link_bytes(&mut self, bytes: &[u8]) {
        self.real.link_bytes(bytes);
    }
    fn exchange(&mut self, tx: &[u8]) -> Vec<u8> {
        if tx.len() != FRAME_BYTES {
            // not a frame of the code channel's link: nothing to compare (counted in the report)
            self.uncompared += 1;
            return self.real.exchange(tx);
        }
        let probed = self.probe.as_mut().map(|p| p.frame(tx));
        let tx = probed.as_deref().unwrap_or(tx);
        let rx = self.real.exchange(tx);
        let model = self.link.exchange(tx);
        self.sync.see(tx);
        self.diffs.compare(&rx, &model, self.sync.known);
        self.stream.frame(tx, &rx);
        rx
    }
}

impl Drop for ShadowPeer {
    fn drop(&mut self) {
        let _ = self.stream.out.flush();
        let mut report = self.diffs.report();
        report["uncompared_frames"] = self.uncompared.into();
        if let Some(p) = &self.probe {
            report["probe_chunks"] = p.injected().into();
        }
        let _ = std::fs::write(&self.report_path, report.to_string());
        eprintln!(
            "link shadow: {} frames, {} differing offsets ({})",
            self.diffs.frames,
            self.diffs.by_offset.len(),
            self.report_path.display()
        );
        // A shadow that skipped frames proves nothing about them: the run fails, not just the report.
        if self.uncompared > 0 && !std::thread::panicking() {
            eprintln!(
                "link shadow: FAILED, {} frame(s) were not compared (a frame longer than the stock record: an image that widens the wire); \
                 the shadow compares stock-length frames only ({})",
                self.uncompared,
                self.report_path.display()
            );
            std::process::exit(3);
        }
    }
}

/// Wrap `real`: its replies are compared with those of `link` and recorded under `dir`.
pub fn wrap(
    real: Box<dyn Peer>,
    link: LinkPeer,
    geometry: LinkGeometry,
    dir: &Path,
) -> Result<Box<dyn Peer>, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("DIGI_LINK_SHADOW: {e}"))?;
    static SESSION: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = SESSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let stem = format!("shadow-{}-{n:03}", std::process::id());
    let path = dir.join(format!("{stem}.dkls"));
    let mut out =
        BufWriter::new(File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?);
    let header = [
        geometry.tail.off as u32,
        geometry.tail.words as u32,
        geometry.area_bytes,
        geometry.window_rows[0],
        geometry.window_rows[1],
    ];
    let _ = out.write_all(MAGIC);
    for word in header {
        let _ = out.write_all(&word.to_le_bytes());
    }
    Ok(Box::new(ShadowPeer {
        real,
        link,
        sync: Sync {
            tail: geometry.tail,
            known: false,
        },
        diffs: Differences::default(),
        probe: std::env::var_os("DIGI_LINK_SHADOW_PROBE").map(|_| Probe::new(geometry)),
        stream: Stream {
            out,
            last: vec![0; FRAME_BYTES],
            tail: geometry.tail,
        },
        report_path: dir.join(format!("{stem}.json")),
        uncompared: 0,
    }))
}

/// Run a fresh [`LinkPeer`] over a recorded `.dkls` and compare each of its replies with the recorded one.
pub fn replay(path: &Path) -> Result<Differences, String> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|mut f| f.read_to_end(&mut bytes))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.get(..8) != Some(MAGIC.as_slice()) || bytes.len() < 28 {
        return Err(format!("{}: not a DKLS2 stream", path.display()));
    }
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    let geometry = LinkGeometry {
        tail: Tail {
            off: word(8) as usize,
            words: word(12) as usize,
        },
        area_bytes: word(16),
        window_rows: [word(20), word(24)],
        wire_extra: 0,
        pool_pages: 0,
        bases: Default::default(), // replies only: the words the ColdFire wrote are not compared here
    };
    let mut link = LinkPeer::new(geometry);
    let mut sync = Sync {
        tail: geometry.tail,
        known: false,
    };
    let mut diffs = Differences::default();
    let (mut at, mut real) = (28, vec![0u8; FRAME_BYTES]);
    let truncated = || format!("{}: truncated", path.display());
    while at < bytes.len() {
        let n = u32::from_le_bytes(
            bytes
                .get(at..at + 4)
                .ok_or_else(truncated)?
                .try_into()
                .unwrap(),
        ) as usize;
        at += 4;
        for _ in 0..n {
            let entry = bytes.get(at..at + 3).ok_or_else(truncated)?;
            real[u16::from_le_bytes([entry[0], entry[1]]) as usize] = entry[2];
            at += 3;
        }
        let mut tx = vec![0u8; FRAME_BYTES];
        if *bytes.get(at).ok_or_else(truncated)? == 1 {
            let len = 4 * geometry.tail.words;
            tx[geometry.tail.off..geometry.tail.off + len]
                .copy_from_slice(bytes.get(at + 1..at + 1 + len).ok_or_else(truncated)?);
            at += len;
        }
        at += 1;
        let model = link.exchange(&tx);
        sync.see(&tx);
        diffs.compare(&real, &model, sync.known);
    }
    Ok(diffs)
}
