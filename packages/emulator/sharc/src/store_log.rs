//! Interpreter store log (diagnostic): one row per instruction and stored
//! word. `SHARC_STORELOG=all|pc|lo-hi[,...]` (hex software PCs, ranges
//! inclusive), `SHARC_STORELOG_OUT=path.csv` (the second engine of a process
//! writes `path-1.csv`, and so on), optional
//! `SHARC_STORELOG_ADDR=addr|lo-hi[,...]` (hex byte addresses; `0x2464d8` also
//! matches its alias `0x282464d8`), `SHARC_STORELOG_ICOUNT=lo:hi` (decimal
//! engine icount window, inclusive) and `SHARC_STORELOG_LIMIT=n` (max rows,
//! default 1000000).
//!
//! Rows are `order,icount,pc,addr,width,old,new`: `addr` is the lowest byte the
//! instruction stored in that 32-bit word, `width` the bytes stored, `old` and
//! `new` their little-endian value (`old` is `?` when a byte had no value yet).
//! A store of the value already there is a row too. A write to an MMR is a row
//! with `addr` = `MMR`: the undo log does not name it. The store forms that
//! name their address (direct, or a post-modify's index register before the
//! step) give `MMR@addr`. Trailing `#` lines say
//! when the limit cut the log and how many instructions of the window the
//! interpreter did not run.
//!
//! Only interpreter steps are logged, from the instruction's undo log
//! (`St::probe_note`). Compiled blocks and the fast tier must be off
//! (`--diag storelog=SPEC` sets that), and the idle skip is off while the log is
//! on. Writes by the accelerators' DMA are not instructions' stores and are not
//! seen.

use std::io::Write;

use crate::rt::{Insn, R, St, Sym};

/// The bit of an address that `0x2800_0000`-aliased (canonical) bytes carry.
const ALIAS: u32 = 0x2800_0000;

/// The old byte and old flags of each byte of a 32-bit word that was stored.
type Lanes = [Option<(u8, u8)>; 4];

/// Inclusive hex ranges; `None` means everything.
struct Ranges(Option<Vec<(u64, u64)>>);

impl Ranges {
    fn parse(spec: &str) -> Result<Ranges, String> {
        let hex = |s: &str| {
            u64::from_str_radix(s.trim().trim_start_matches("0x"), 16)
                .map_err(|_| format!("bad item {s:?}"))
        };
        let mut v = Vec::new();
        for item in spec.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            if item == "all" {
                return Ok(Ranges(None));
            }
            let (a, b) = item.split_once('-').unwrap_or((item, item));
            v.push((hex(a)?, hex(b)?));
        }
        if v.is_empty() {
            return Err("no items".into());
        }
        Ok(Ranges(Some(v)))
    }

    fn holds(&self, x: u64) -> bool {
        self.0
            .as_ref()
            .is_none_or(|v| v.iter().any(|&(a, b)| (a..=b).contains(&x)))
    }
}

/// Which instruction forms name the address they store at.
struct Forms {
    /// Type14: the address is in the instruction.
    direct: [Option<Sym>; 2],
    /// Always post-modify: the address is the index register.
    post: [Option<Sym>; 3],
    /// Post-modify when `u` is set.
    post_if_u: [Option<Sym>; 6],
    i: Option<Sym>,
    g: Option<Sym>,
    u: Option<Sym>,
    addr: [Option<Sym>; 2],
}

impl Forms {
    fn new(s: &St) -> Forms {
        let sym = |name| (s.core.sym_of)(name);
        Forms {
            direct: ["14a", "14d"].map(sym),
            post: ["16a", "16b", "6a_mem"].map(sym),
            post_if_u: ["3a", "3b", "3d", "4a", "4b", "4d"].map(sym),
            i: sym("i"),
            g: sym("g"),
            u: sym("u"),
            addr: ["addr[31:16]", "addr[15:0]"].map(sym),
        }
    }

    /// The address INSN is about to access, where the instruction names it.
    fn address(&self, s: &St, insn: &Insn) -> Option<u32> {
        let field = |k: Option<Sym>| k.and_then(|k| insn.fields.lookup(k)).map(|e| e.4 as u32);
        let form = Some(insn.type_name);
        if self.direct.contains(&form) {
            let [hi, lo] = self.addr.map(field);
            return Some(hi? << 16 | lo?);
        }
        let post = self.post.contains(&form)
            || (self.post_if_u.contains(&form) && field(self.u) == Some(1));
        if !post {
            return None;
        }
        let index = field(self.i)? + 8 * field(self.g).unwrap_or(0);
        let v = s.r[16 + index as usize];
        v.is_c().then_some(v.b)
    }
}

pub struct StoreLog {
    out: std::io::BufWriter<std::fs::File>,
    pcs: Ranges,
    addrs: Ranges,
    /// The icount window, inclusive.
    window: (u64, u64),
    left: u64,
    order: u64,
    /// The icount of the last instruction the interpreter ran.
    last: Option<u64>,
    missed: u64,
    cut: bool,
    /// Resolved at the first logged step, from the engine's core.
    forms: Option<Forms>,
}

/// The output path of the ENGINE-th log of this process: the first keeps PATH,
/// the next get `-ENGINE` before the extension.
fn numbered(path: &std::path::Path, engine: usize) -> std::path::PathBuf {
    if engine == 0 {
        return path.to_path_buf();
    }
    let mut name = path.file_stem().unwrap_or_default().to_os_string();
    name.push(format!("-{engine}"));
    if let Some(ext) = path.extension() {
        name.push(".");
        name.push(ext);
    }
    path.with_file_name(name)
}

impl StoreLog {
    pub fn from_env() -> Option<Box<StoreLog>> {
        let spec = std::env::var("SHARC_STORELOG").ok()?;
        let path = crate::diag::out_path("SHARC_STORELOG_OUT", "storelog.csv")?;
        // `{pid}` in the path becomes the process id (several emulators of one run)
        let path = path
            .to_string_lossy()
            .replace("{pid}", &std::process::id().to_string());
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        // one file per engine: a reload or a second device in one process
        static ENGINES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let engine = ENGINES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let made = StoreLog::create(
            &numbered(std::path::Path::new(&path), engine),
            &spec,
            var("SHARC_STORELOG_ADDR").as_deref(),
            var("SHARC_STORELOG_ICOUNT").as_deref(),
            var("SHARC_STORELOG_LIMIT").as_deref(),
        );
        match made {
            Ok(log) => Some(Box::new(log)),
            Err(e) => {
                eprintln!("SHARC_STORELOG: {e}; store log disabled");
                None
            }
        }
    }

    pub fn create(
        path: &std::path::Path,
        pcs: &str,
        addrs: Option<&str>,
        window: Option<&str>,
        limit: Option<&str>,
    ) -> Result<StoreLog, String> {
        let pcs = Ranges::parse(pcs)?;
        let addrs = addrs.map_or(Ok(Ranges(None)), Ranges::parse)?;
        let window = window.map_or(Ok((0, u64::MAX)), |w| {
            w.split_once(':')
                .and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?)))
                .ok_or(format!("window {w:?}: want lo:hi"))
        })?;
        let left = limit.map_or(Ok(1_000_000), |n| {
            n.trim().parse().map_err(|_| format!("bad limit {n:?}"))
        })?;
        let file = std::fs::File::create(path).map_err(|e| format!("{path:?}: {e}"))?;
        let mut out = std::io::BufWriter::new(file);
        let _ = writeln!(out, "order,icount,pc,addr,width,old,new");
        Ok(StoreLog {
            out,
            pcs,
            addrs,
            window,
            left,
            order: 0,
            last: None,
            missed: 0,
            cut: false,
            forms: None,
        })
    }

    /// Run one interpreter instruction with `exec` and log what it stored.
    pub fn step(&mut self, s: &mut St, insn: Insn, exec: fn(&mut St, Insn) -> R<()>) -> R<()> {
        let (pc, icount) = (s.pc_sw as u64, s.icount);
        self.count_missed(icount);
        let (lo, hi) = self.window;
        if icount < lo || icount > hi || !self.pcs.holds(pc) {
            return exec(s, insn);
        }
        // before the step: a post-modify moves the index register
        let forms = self.forms.get_or_insert_with(|| Forms::new(s));
        let named = forms.address(s, &insn);
        s.probe = Some(Vec::new());
        s.probe_bad = false;
        let done = exec(s, insn);
        let bytes = s.probe.take().unwrap_or_default();
        if done.is_ok() {
            self.rows(s, (icount, pc), &bytes, named);
        }
        done
    }

    /// Instructions of the window between the last interpreted one and ICOUNT
    /// ran somewhere the log cannot see.
    fn count_missed(&mut self, icount: u64) {
        if let Some(last) = self.last {
            let from = (last + 1).max(self.window.0);
            let to = icount.min(self.window.1.saturating_add(1));
            self.missed += to.saturating_sub(from);
        }
        self.last = Some(icount);
    }

    /// The rows of one completed instruction: its stored bytes (address, old
    /// byte, old flags) by 32-bit word, then its MMR write.
    fn rows(
        &mut self,
        s: &St,
        (icount, pc): (u64, u64),
        bytes: &[(u32, u8, u8)],
        named: Option<u32>,
    ) {
        if self.cut {
            return;
        }
        // (word address, old byte per lane), in the order first stored.
        let mut words: Vec<(u32, Lanes)> = Vec::new();
        for &(a, old, flags) in bytes {
            let (word, lane) = (a & !3, (a & 3) as usize);
            let i = words.iter().position(|w| w.0 == word).unwrap_or_else(|| {
                words.push((word, [None; 4]));
                words.len() - 1
            });
            words[i].1[lane].get_or_insert((old, flags));
        }
        for (word, lanes) in words {
            let mut lane = 0;
            while lane < 4 {
                let run = lanes[lane..].iter().take_while(|b| b.is_some()).count();
                if run > 0 {
                    self.word_row(s, icount, pc, word + lane as u32, &lanes[lane..lane + run]);
                }
                lane += run.max(1);
            }
        }
        if s.probe_bad {
            // No address to filter on: an address filter leaves MMR rows out.
            if self.addrs.0.is_none() {
                let at = named.map_or(String::new(), |a| format!("@{a:#x}"));
                self.row(icount, pc, &format!("MMR{at},,,"));
            }
        }
    }

    fn word_row(&mut self, s: &St, icount: u64, pc: u64, addr: u32, old: &[Option<(u8, u8)>]) {
        let wanted = (addr..addr + old.len() as u32).any(|a| {
            self.addrs.holds(a as u64) || (a >= ALIAS && self.addrs.holds((a - ALIAS) as u64))
        });
        if !wanted {
            return;
        }
        let digits = 2 * old.len();
        let hex = |v: Option<u32>| v.map_or("?".into(), |v| format!("{v:#0w$x}", w = digits + 2));
        let join = |bytes: &mut dyn Iterator<Item = Option<u8>>| {
            bytes
                .enumerate()
                .try_fold(0u32, |v, (k, b)| Some(v | (b? as u32) << (8 * k)))
        };
        // Flag bit 0: the byte had a value before this store.
        let was = join(&mut old.iter().map(|b| b.filter(|b| b.1 & 1 != 0).map(|b| b.0)));
        let now = join(&mut (0..old.len() as u32).map(|k| Some(s.mem.byte(addr + k))));
        let text = format!("{addr:#x},{},{},{}", old.len(), hex(was), hex(now));
        self.row(icount, pc, &text);
    }

    fn row(&mut self, icount: u64, pc: u64, text: &str) {
        if self.left == 0 {
            self.cut = true;
            return;
        }
        self.left -= 1;
        self.order += 1;
        let _ = writeln!(self.out, "{},{icount},{pc:#x},{text}", self.order);
    }
}

impl Drop for StoreLog {
    fn drop(&mut self) {
        if self.cut {
            let _ = writeln!(self.out, "#limit reached: later stores are not logged");
        }
        if self.missed > 0 {
            let _ = writeln!(self.out, "#not-interpreted {}", self.missed);
            eprintln!(
                "SHARC_STORELOG: {} instructions of the window ran outside the interpreter; their stores are not logged",
                self.missed
            );
        }
        let _ = self.out.flush();
    }
}

#[cfg(all(test, sharc_gen))]
mod tests;
