//! The last fault of the device (docs/findings/ the fault trace): a CPU crash or a DSP stop, kept in the settings store as the key `dk/fault` so that it
//! survives power cycles, and the ABOUT rows made from it. Pure code: the record format and the row text, no hardware.
//!
//! The settings value is 40 bytes, big-endian words:
//!   0 `FLT1`   1 kind (1 CPU crash, 2 DSP stopped) | site << 8 | core step << 16   2 id (DSP: machine type, or the row's byte offset in the effect table; 0 for a CPU crash)
//!   3 module step (the number the module stored with `DK_STEP`; 0 none)   4 the program counter (CPU crash), or the raw `last` word of the DSP site
//!   5 runtime version   6..9 the name of the module in which it happened (16 bytes, NUL padded; empty: none)
//! A CPU crash with site `SITE_RUNNING` names the module that was running: the PC is in no module (the firmware or the runtime, on that module's call).
//! The core step is the DSP table's stage: 4 the core is about to call the module (CALL), 5 it returned (RET).

pub const KEY: &[u8] = b"dk/fault";
pub const MAGIC: u32 = 0x464c_5431; // "FLT1"
pub const BYTES: usize = 40;

pub const KIND_CPU: u32 = 1;
pub const KIND_DSP: u32 = 2;
pub const KIND_PANIC: u32 = 3;

/// Words asked of `dl_diag` (a word the DSP was not asked for is `crate::reply::UNKNOWN`; word 30 is who runs now, `crate::reply::Who`), and the word of its output that the DSP counts up while it runs (the heartbeat). The layout is `core/dsp-link`'s
/// (its README): word 0 is `0xD1A6` with the count in the high half, word 1 the link hook's block beat, word 2 the voice hook's, words 3 to 13 the
/// context registers, word 14 the last breadcrumb (stage | voice << 8 | machine type << 16), word 15 the dispatches to registered machine types, word 16 the routines that returned,
/// words 17 to 23 the guard of `core/dsp-voice` (finding 51; the machines service logs them, `DspPart::diag`): 17 faults (16 bits) | kind << 16 | machine types disabled << 24, 18 type | voice << 16 of the last fault, 19 to 22 the
/// eight parameter words of that call in pairs, 23 the type disabled last. The fault table (always, even without `core/dsp-voice`): 24 `last` of `core/fx`
/// (stage | site << 8 | row byte offset << 16: stage 4 the core is about to call the module, 5 it returned; site 2 master, 3 send), 25 the module step (`DK_STEP`: the block tail copies the module's static word `_dk_step` into every record),
/// 26 and 27 the module calls of the master and the send route, 28 effect faults (16 bits) | row of the last fault (byte offset + 1) << 16, 29 the
/// address of this reply record, 30 who runs now (`core/dsp-link` puts the record's byte here in place of the DSP's own word), 31 the effect row switched off last (byte offset + 1; words 28 and 31 are the fx service's). The core keeps the heartbeat,
/// the breadcrumb words 14, 24 and 25 and the raw log of the block; each service reads the words it owns in `DspPart::diag`.
/// If it moves the heartbeat, change `DIAG_HEARTBEAT` here and nothing else.
pub const DIAG_WORDS: usize = 32;

/// Word of the diagnostics block that the DSP counts up while it runs (the heartbeat).
pub const DIAG_HEARTBEAT: usize = 1;
/// The low half of word 0 of a diagnostics block (not the `DIAG_MAGIC` of `DkrtDiag`).
pub const DIAG_MAGIC: u32 = 0xd1a6;

/// What the heartbeat watch knows when the DSP has stopped (dlog.rs).
pub struct Hang {
    pub site: u32,
    pub id: u32,
    pub stage: u32,
    pub step: u32,
    pub last: u32,
    /// Module record index that owns the site's machine type or effect row (`usize::MAX`: none).
    pub module: usize,
    pub diag: [u32; DIAG_WORDS],
}

pub const SITE_NONE: u32 = 0;
pub const SITE_VOICE: u32 = 1;
pub const SITE_FX_MASTER: u32 = 2;
pub const SITE_FX_SEND: u32 = 3;
/// A CPU crash only: the named module was running and does not hold the PC.
pub const SITE_RUNNING: u32 = 4;
/// Asked of `attribute` only, never recorded: the machine of a registry row (`id` = row << 16, so that no reader of an effect table offset takes it
/// for a row of its own).
pub const SITE_VOICE_ROW: u32 = 5;

pub const STAGE_CALL: u32 = 4;
pub const STAGE_RET: u32 = 5;

/// Characters of an ABOUT row (the menu shows 22).
pub const ROW: usize = 18;
pub const ROWS: usize = 4;
/// Bytes of a row in `DkrtDiag.fault_text`: the text and a NUL.
pub const ROW_BYTES: usize = 24;
/// Bytes of the module name that the fault record keeps. The name is NUL padded, so a name of this length has no NUL. ABOUT shows fewer characters: what follows `IN ` in a row of [`ROW`].
pub const NAME_BYTES: usize = 16;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fault {
    pub kind: u32,
    pub site: u32,
    pub stage: u32,
    pub id: u32,
    pub step: u32,
    /// The PC of a CPU crash; the raw `last` word of the site for a DSP stop.
    pub at: u32,
    pub runtime: u32,
    pub name: [u8; NAME_BYTES],
}

impl Fault {
    pub const fn empty() -> Fault {
        Fault {
            kind: 0,
            site: 0,
            stage: 0,
            id: 0,
            step: 0,
            at: 0,
            runtime: 0,
            name: [0; NAME_BYTES],
        }
    }

    pub fn encode(&self) -> [u8; BYTES] {
        let mut b = [0u8; BYTES];
        let w = [
            MAGIC,
            self.kind & 0xff | (self.site & 0xff) << 8 | (self.stage & 0xff) << 16,
            self.id,
            self.step,
            self.at,
            self.runtime,
        ];
        let mut i = 0;
        while i < 6 {
            b[4 * i..4 * i + 4].copy_from_slice(&w[i].to_be_bytes());
            i += 1;
        }
        b[24..24 + NAME_BYTES].copy_from_slice(&self.name);
        b
    }

    pub fn decode(b: &[u8]) -> Option<Fault> {
        if b.len() < BYTES {
            return None;
        }
        let w = |i: usize| u32::from_be_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]);
        if w(0) != MAGIC {
            return None;
        }
        let k = w(1);
        let kind = k & 0xff;
        if kind != KIND_CPU && kind != KIND_DSP && kind != KIND_PANIC {
            return None;
        }
        let mut name = [0u8; NAME_BYTES];
        name.copy_from_slice(&b[24..24 + NAME_BYTES]);
        Some(Fault {
            kind,
            site: (k >> 8) & 0xff,
            stage: (k >> 16) & 0xff,
            id: w(2),
            step: w(3),
            at: w(4),
            runtime: w(5),
            name,
        })
    }
}

/// The module name as shown: after the last `/`, upper case, at most `max` characters.
fn name_text(name: &[u8; NAME_BYTES], out: &mut Row, max: usize) {
    let mut n = 0;
    while n < NAME_BYTES && name[n] != 0 {
        n += 1;
    }
    let mut start = 0;
    let mut i = 0;
    while i < n {
        if name[i] == b'/' {
            start = i + 1;
        }
        i += 1;
    }
    let mut k = start;
    while k < n && k - start < max {
        out.c(name[k].to_ascii_uppercase());
        k += 1;
    }
}

/// A row being built: at most `ROW` characters, the rest is dropped.
pub struct Row {
    pub b: [u8; ROW_BYTES],
    pub n: usize,
}

impl Row {
    pub const fn new() -> Row {
        Row {
            b: [0; ROW_BYTES],
            n: 0,
        }
    }
    pub fn c(&mut self, c: u8) {
        if self.n < ROW {
            self.b[self.n] = c;
            self.n += 1;
        }
    }
    pub fn s(&mut self, s: &str) {
        for c in s.bytes() {
            self.c(c);
        }
    }
    pub fn num(&mut self, mut v: u32) {
        let mut d = [0u8; 10];
        let mut n = 0;
        loop {
            d[n] = b'0' + (v % 10) as u8;
            n += 1;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        while n > 0 {
            n -= 1;
            self.c(d[n]);
        }
    }
    pub fn hex8(&mut self, v: u32) {
        let mut i = 8;
        while i > 0 {
            i -= 1;
            let nib = ((v >> (4 * i)) & 15) as u8;
            self.c(if nib < 10 {
                b'0' + nib
            } else {
                b'A' + nib - 10
            });
        }
    }
}

/// The text of the core step when the module stored no step of its own.
fn core_step(stage: u32) -> &'static str {
    match stage {
        STAGE_CALL => "CALL",
        STAGE_RET => "RET",
        1 => "ENTER",
        _ => "?",
    }
}

/// The ABOUT rows of a fault (`FAULT: ...`, `IN <MODULE>` or `WHILE <MODULE>` + `WAS RUNNING`, and the place: `PC` of a CPU crash, or the site and the step of a DSP stop).
/// Every row is at most `ROW` (18) characters: ABOUT rows are cut at about 18 characters on DT2.
/// Returns the rows made: 3, 2 for a panic, 4 for a crash while a module was running.
pub fn rows(f: &Fault, out: &mut [Row; ROWS]) -> usize {
    let mut r0 = Row::new();
    r0.s(match f.kind {
        KIND_CPU => "FAULT: CPU CRASH",
        KIND_PANIC => "FAULT: CPU PANIC",
        _ => "FAULT: DSP STOP",
    });
    out[0] = r0;
    let mut r1 = Row::new();
    let running = f.kind == KIND_CPU && f.site == SITE_RUNNING && f.name[0] != 0;
    if running {
        r1.s("WHILE ");
        name_text(&f.name, &mut r1, ROW - 6);
    } else if f.name[0] != 0 {
        r1.s("IN ");
        name_text(&f.name, &mut r1, ROW - 3);
    } else if f.kind == KIND_CPU {
        r1.s("IN FIRMWARE");
    } else {
        r1.s("IN UNKNOWN");
    }
    out[1] = r1;
    if f.kind == KIND_PANIC {
        // the panic has no PC: the stack is in the log
        return 2;
    }
    let mut r2 = Row::new();
    if f.kind == KIND_CPU {
        r2.s("PC ");
        r2.hex8(f.at);
    } else {
        match f.site {
            SITE_VOICE => r2.s("VOICE"),
            SITE_FX_MASTER => r2.s("FX MASTER"),
            SITE_FX_SEND => r2.s("FX SEND"),
            _ => r2.s("SITE UNKNOWN"),
        }
        if f.site != SITE_NONE {
            r2.s(" ");
            if f.step != 0 && f.step != crate::reply::UNKNOWN {
                r2.s("STEP ");
                r2.num(f.step);
            } else {
                r2.s(core_step(f.stage));
            }
        }
    }
    if running {
        let mut said = Row::new();
        said.s("WAS RUNNING");
        out[2] = said;
        out[3] = r2;
        return 4;
    }
    out[2] = r2;
    3
}

/// Whether an event of the log goes into the tail of the crash record (the last events before a crash or a stop). The periodic info events
/// `HEALTH` and `DSP_DIAG` do not: a burst of them can fill the whole tail and push out the boot's `MOD_LOAD` and `MOD_DSP` results. An error
/// flagged event of these kinds stays, and so does every other kind.
pub fn tail_keeps(kind: u16, flags: u16) -> bool {
    use crate::gen_sdk::logk;
    (kind != logk::HEALTH && kind != logk::DSP_DIAG) || flags & logk::F_ERROR != 0
}

#[cfg(test)]
mod tests;
