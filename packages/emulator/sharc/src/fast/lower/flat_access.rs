//! Flat memory accesses: a load or store at any plain address when no window
//! serves it.
//!
//! The hot path reads the engine memory's direct entry of the 4 KiB block
//! (`Mem::direct_read` / `direct_write` inline): most blocks need none of the
//! tests below, so one table load and a null and alignment test are all. A
//! null entry or an unaligned address branches to a cold block that goes
//! through the page table (`Mem::fast_read` / `fast_write` inline,
//! `flat_rules`), with the rules that follow. That branch ignores the
//! instruction's condition, because a conditional load still reads; the cold
//! block then gives an instruction that does not run a readable address and
//! skips the rules.
//!
//! There the access leaves the kernel (before the instruction) unless the page
//! exists, every byte is present (loads) or already an overlay byte (stores)
//! and, for a store, the page is not code-watched. The checks that fail
//! often enough to matter do not leave: they branch to a cold block placed
//! after the kernel body (`Lower::cold`), so the hot path adds no operation.
//!
//! * A page the loader backs only up to some byte (the tail of the loaded data
//!   image) holds the bytes above at the short-word alias. The engine picks
//!   the alias for an access whose first byte is absent at the address
//!   itself, byte by byte (`_canonical_dm_address`); the page table aliases a
//!   whole page only when the page does not exist. The cold block resolves
//!   the alias page and repeats the checks there.
//! * A store on a decode-watched page leaves only when it overlaps a 2-byte
//!   unit a cached decode read (`Mem::note_watched_n` bumps `dec_gen` there);
//!   a store that overlaps none changes nothing the watches track.

use super::*;

/// What a failed flat check does.
#[derive(Clone, Copy)]
enum Miss {
    /// Leave the kernel before the instruction (a guard).
    Exit,
    /// Branch to the cold block at this label.
    Cold(u32),
}

/// The access the cold alias block repeats the checks for.
#[derive(Clone, Copy)]
struct Site {
    addr: Val,
    page: Val,
    o16: Val,
    bit: Val,
    bytes: u8,
    write: bool,
}

impl Lower {
    /// The base and offset of a guarded access of BYTES (1, 2 or 4) bytes at
    /// byte address ADDR (see the module doc). No address range is needed.
    pub fn flat_access(&mut self, addr: Val, bytes: u8, write: bool) -> LR<(Val, Val)> {
        use crate::mem::BLOCK_BITS;
        let ptr64 = self.flat_ptr64();
        // Cold blocks reuse the instruction's `!cond`: define it where it
        // dominates them.
        if self.cond.is_some() {
            self.not_cond();
        }
        let table = self.emit(
            Ty::I64,
            Op::Ctx64(if write {
                CTX_DIRECT_STORE
            } else {
                CTX_DIRECT_LOAD
            }),
        );
        let bits = self.ci(BLOCK_BITS);
        let idx = self.bin(Bin::ShrU, addr, bits);
        let (null, base) = self.direct_entry(table, idx, ptr64);
        let bad = if bytes > 1 {
            let low = self.ci(bytes as u32 - 1);
            let rest = self.bin(Bin::And, addr, low);
            let zero = self.ci(0);
            let unaligned = self.bin(Bin::Ne, rest, zero);
            self.bin(Bin::Or, null, unaligned)
        } else {
            null
        };
        let pv = self.flat_page_var();
        let ov = self.flat_off_var();
        let rules = self.new_label();
        let cont = self.new_label();
        // Not masked by the condition: a load happens whether or not the
        // instruction runs, so a null entry may never reach it.
        self.body.push(Inst::BrIf {
            c: bad,
            target: rules,
        });
        self.body.push(Inst::Set(pv, base));
        self.body.push(Inst::Set(ov, addr));
        self.body.push(Inst::Label(cont));
        self.cold(|l| {
            l.body.push(Inst::Label(rules));
            let skip = l.cond.is_some().then(|| {
                let skip = l.new_label();
                let nc = l.not_cond();
                l.body.push(Inst::BrIf {
                    c: nc,
                    target: skip,
                });
                skip
            });
            let o16 = l.flat_rules(addr, bytes, write, ptr64);
            l.body.push(Inst::Set(ov, o16));
            l.body.push(Inst::Jump(cont));
            // Not executing: the rules do not apply; give the load an address
            // it can read (the direct table itself), its value unused.
            if let Some(skip) = skip {
                l.body.push(Inst::Label(skip));
                l.body.push(Inst::Set(pv, table));
                let zero = l.ci(0);
                l.body.push(Inst::Set(ov, zero));
                l.body.push(Inst::Jump(cont));
            }
        });
        let base = self.emit(Ty::I64, Op::GetVar(pv));
        let off = self.emit(Ty::I32, Op::GetVar(ov));
        Ok((base, off))
    }

    /// The direct entry IDX of TABLE: whether it is null (0/1) and the pointer
    /// (64-bit).
    fn direct_entry(&mut self, table: Val, idx: Val, ptr64: bool) -> (Val, Val) {
        let psh = self.ci(if ptr64 { 3 } else { 2 });
        let eoff = self.bin(Bin::Shl, idx, psh);
        if ptr64 {
            let base = self.emit(
                Ty::I64,
                Op::Load64 {
                    base: table,
                    off: eoff,
                },
            );
            (self.un(Un::IsZero64, base), base)
        } else {
            let lo = self.emit(
                Ty::I32,
                Op::Load32 {
                    base: table,
                    off: eoff,
                },
            );
            let zero = self.ci(0);
            let null = self.bin(Bin::Eq, lo, zero);
            (null, self.emit(Ty::I64, Op::Un(Un::Zext, lo)))
        }
    }

    /// The access by the rules, through the page table: leaves the page in
    /// `flat_page_var` and returns the offset in it. Loads must stay on one
    /// page; stores must stay inside one 32-bit word of the bitmaps.
    fn flat_rules(&mut self, addr: Val, bytes: u8, write: bool, ptr64: bool) -> Val {
        use crate::mem::{PAGE_BITS, PAGE_SIZE};
        let eff = self.emit(Ty::I64, Op::Ctx64(CTX_FLAT_EFF));
        let bits = self.ci(PAGE_BITS);
        let idx = self.bin(Bin::ShrU, addr, bits);
        let (nz, page) = self.flat_entry(eff, idx, ptr64);
        self.guard(nz);
        let mask16 = self.ci((1 << PAGE_BITS) - 1);
        let o16 = self.bin(Bin::And, addr, mask16);
        let c31 = self.ci(31);
        let bit = self.bin(Bin::And, o16, c31);
        let (offset, room) = if write || bytes == 1 {
            // Keep stores inside one bitmap word.
            (bit, 32 - bytes as u32)
        } else {
            (o16, PAGE_SIZE as u32 - bytes as u32)
        };
        let room = self.ci(room);
        let fits = self.bin(Bin::LeU, offset, room);
        self.guard(fits);
        let pv = self.flat_page_var();
        let alias = self.new_label();
        let cont = self.new_label();
        self.flat_bitmap(page, o16, bit, bytes, write, Miss::Cold(alias));
        let watched = write.then(|| {
            let watch = self.emit(Ty::I64, Op::Ctx64(CTX_FLAT_WATCH));
            let w = self.emit(
                Ty::I32,
                Op::LoadN {
                    base: watch,
                    off: idx,
                    bytes: 1,
                },
            );
            let zero = self.ci(0);
            let bad = self.bin(Bin::Ne, w, zero);
            let label = self.new_label();
            self.miss(bad, Miss::Cold(label));
            (label, w)
        });
        self.body.push(Inst::Set(pv, page));
        self.body.push(Inst::Label(cont));
        // The aliased tail of a partly loader-backed page.
        self.cold(|l| {
            l.body.push(Inst::Label(alias));
            let site = Site {
                addr,
                page,
                o16,
                bit,
                bytes,
                write,
            };
            l.flat_alias(site, pv, ptr64);
            l.body.push(Inst::Jump(cont));
        });
        // A store on a watched page that holds no code and overlaps no decode.
        if let Some((label, w)) = watched {
            self.cold(|l| {
                l.body.push(Inst::Label(label));
                l.flat_watched_store(w, idx, o16, bytes, ptr64);
                l.body.push(Inst::Set(pv, page));
                l.body.push(Inst::Jump(cont));
            });
        }
        o16
    }

    /// The cold block of an access whose bytes the page of ADDR does not hold:
    /// when the first byte is absent there and the address lies below the
    /// alias base, the engine takes every byte from the alias page; repeat the
    /// checks on it. Anything else leaves the kernel.
    fn flat_alias(&mut self, site: Site, pv: Var, ptr64: bool) {
        let Site {
            addr,
            page,
            o16,
            bit,
            bytes,
            write,
        } = site;
        use crate::mem::{PAGE_BITS, PAGE_PRESENT_OFF};
        let zero = self.ci(0);
        let c5 = self.ci(5);
        let c2 = self.ci(2);
        let word = self.bin(Bin::ShrU, o16, c5);
        let word4 = self.bin(Bin::Shl, word, c2);
        let poff = self.ci(PAGE_PRESENT_OFF);
        let pmoff = self.bin(Bin::Add, word4, poff);
        let pbm = self.emit(
            Ty::I32,
            Op::Load32 {
                base: page,
                off: pmoff,
            },
        );
        let pbit = self.bin(Bin::ShrU, pbm, bit);
        let one = self.ci(1);
        let pbit = self.bin(Bin::And, pbit, one);
        let absent = self.bin(Bin::Eq, pbit, zero);
        self.guard(absent);
        let abase = self.ci((crate::mem::ALIAS_PAGES as u32) << PAGE_BITS);
        let below = self.bin(Bin::LtU, addr, abase);
        self.guard(below);
        let aliased = self.bin(Bin::Add, addr, abase);
        let eff = self.emit(Ty::I64, Op::Ctx64(CTX_FLAT_EFF));
        let bits = self.ci(PAGE_BITS);
        let idx = self.bin(Bin::ShrU, aliased, bits);
        let (nz, apage) = self.flat_entry(eff, idx, ptr64);
        self.guard(nz);
        self.flat_bitmap(apage, o16, bit, bytes, write, Miss::Exit);
        self.body.push(Inst::Set(pv, apage));
        if write {
            let watch = self.emit(Ty::I64, Op::Ctx64(CTX_FLAT_WATCH));
            let w = self.emit(
                Ty::I32,
                Op::LoadN {
                    base: watch,
                    off: idx,
                    bytes: 1,
                },
            );
            self.flat_watched_store(w, idx, o16, bytes, ptr64);
        }
    }

    /// A store on page IDX whose watch byte is W: leave when the page holds
    /// code, or when the store overlaps a 2-byte unit a cached decode read.
    fn flat_watched_store(&mut self, w: Val, idx: Val, o16: Val, bytes: u8, ptr64: bool) {
        let done = self.new_label();
        let zero = self.ci(0);
        let quiet = self.bin(Bin::Eq, w, zero);
        self.body.push(Inst::BrIf {
            c: quiet,
            target: done,
        });
        let code = self.ci(crate::mem::WATCH_CODE as u32);
        let has_code = self.bin(Bin::And, w, code);
        let no_code = self.bin(Bin::Eq, has_code, zero);
        self.guard(no_code);
        let dec = self.emit(Ty::I64, Op::Ctx64(CTX_FLAT_DEC));
        let (nz, dpage) = self.flat_entry(dec, idx, ptr64);
        let none = self.bin(Bin::Eq, nz, zero);
        self.body.push(Inst::BrIf {
            c: none,
            target: done,
        });
        // The units of the store: first, last and (a word) the one between.
        let c1 = self.ci(1);
        let c2 = self.ci(2);
        let c5 = self.ci(5);
        let c31 = self.ci(31);
        let u0 = self.bin(Bin::ShrU, o16, c1);
        let last = self.ci(bytes as u32 - 1);
        let olast = self.bin(Bin::Add, o16, last);
        let u1 = self.bin(Bin::ShrU, olast, c1);
        let mut units = vec![u0];
        if bytes == 4 {
            units.push(self.bin(Bin::Add, u0, c1));
        }
        if bytes > 1 {
            units.push(u1);
        }
        for u in units {
            let uw = self.bin(Bin::ShrU, u, c5);
            let uw4 = self.bin(Bin::Shl, uw, c2);
            let bm = self.emit(
                Ty::I32,
                Op::Load32 {
                    base: dpage,
                    off: uw4,
                },
            );
            let ub = self.bin(Bin::And, u, c31);
            let sh = self.bin(Bin::ShrU, bm, ub);
            let hit = self.bin(Bin::And, sh, c1);
            let clear = self.bin(Bin::Eq, hit, zero);
            self.guard(clear);
        }
        self.body.push(Inst::Label(done));
    }

    /// Check that the BYTES bytes at offset O16 of PAGE are all set in its
    /// present (loads) or dirty (stores) bitmap; BIT is `O16 & 31`.
    #[track_caller]
    fn flat_bitmap(&mut self, page: Val, o16: Val, bit: Val, bytes: u8, write: bool, miss: Miss) {
        use crate::mem::{PAGE_DIRTY_OFF, PAGE_PRESENT_OFF};
        let c5 = self.ci(5);
        let word = self.bin(Bin::ShrU, o16, c5);
        let c2 = self.ci(2);
        let word4 = self.bin(Bin::Shl, word, c2);
        let map = self.ci(if write {
            PAGE_DIRTY_OFF
        } else {
            PAGE_PRESENT_OFF
        });
        let moff = self.bin(Bin::Add, word4, map);
        let bm = self.emit(
            Ty::I32,
            Op::Load32 {
                base: page,
                off: moff,
            },
        );
        let ones = self.ci((1u32 << bytes) - 1);
        let mask = self.bin(Bin::Shl, ones, bit);
        let have = self.bin(Bin::And, bm, mask);
        let bad = self.bin(Bin::Ne, have, mask);
        self.miss(bad, miss);
        if !write && bytes > 1 {
            // The first read keeps both bitmap reads in bounds. Only accesses
            // crossing a bitmap word need the remaining low bits in the next.
            let done = self.new_label();
            let room = self.ci(32 - bytes as u32);
            let fits_word = self.bin(Bin::LeU, bit, room);
            self.body.push(Inst::BrIf {
                c: fits_word,
                target: done,
            });
            let extra = self.ci(bytes as u32 - 1);
            let last = self.bin(Bin::Add, o16, extra);
            let last_word = self.bin(Bin::ShrU, last, c5);
            let last_word4 = self.bin(Bin::Shl, last_word, c2);
            let last_moff = self.bin(Bin::Add, last_word4, map);
            let last_bm = self.emit(
                Ty::I32,
                Op::Load32 {
                    base: page,
                    off: last_moff,
                },
            );
            let c32 = self.ci(32);
            let shift = self.bin(Bin::Sub, c32, bit);
            let tail = self.bin(Bin::ShrU, ones, shift);
            let have = self.bin(Bin::And, last_bm, tail);
            let bad = self.bin(Bin::Ne, have, tail);
            self.miss(bad, miss);
            self.body.push(Inst::Label(done));
        }
    }

    /// Act on a failed check BAD (0/1). A conditional instruction that does
    /// not run fails no check.
    #[track_caller]
    fn miss(&mut self, bad: Val, miss: Miss) {
        match miss {
            Miss::Exit => {
                let zero = self.ci(0);
                let ok = self.bin(Bin::Eq, bad, zero);
                self.guard(ok);
            }
            Miss::Cold(target) => {
                let bad = if self.cond.is_some() {
                    let nc = self.not_cond();
                    let one = self.ci(1);
                    let runs = self.bin(Bin::Xor, nc, one);
                    self.bin(Bin::And, bad, runs)
                } else {
                    bad
                };
                self.body.push(Inst::BrIf { c: bad, target });
            }
        }
    }

    /// The page-table entry IDX of TABLE: whether it is non-null (0/1) and
    /// the page pointer (64-bit).
    fn flat_entry(&mut self, table: Val, idx: Val, ptr64: bool) -> (Val, Val) {
        let psh = self.ci(if ptr64 { 3 } else { 2 });
        let eoff = self.bin(Bin::Shl, idx, psh);
        let lo = self.emit(
            Ty::I32,
            Op::Load32 {
                base: table,
                off: eoff,
            },
        );
        let zero = self.ci(0);
        if ptr64 {
            let four = self.ci(4);
            let hoff = self.bin(Bin::Add, eoff, four);
            let hi = self.emit(
                Ty::I32,
                Op::Load32 {
                    base: table,
                    off: hoff,
                },
            );
            let any = self.bin(Bin::Or, lo, hi);
            let nz = self.bin(Bin::Ne, any, zero);
            let page = self.emit(
                Ty::I64,
                Op::Load64 {
                    base: table,
                    off: eoff,
                },
            );
            (nz, page)
        } else {
            let nz = self.bin(Bin::Ne, lo, zero);
            let page = self.emit(Ty::I64, Op::Un(Un::Zext, lo));
            (nz, page)
        }
    }

    /// Whether the host's pointers are 64 bits (a test may simulate wasm32).
    fn flat_ptr64(&self) -> bool {
        let ptr64 = std::mem::size_of::<usize>() == 8;
        #[cfg(test)]
        let ptr64 = self.flat_ptr64.unwrap_or(ptr64);
        ptr64
    }

    /// As `flat_page_var`, for the offset from it.
    fn flat_off_var(&mut self) -> Var {
        if let Some(v) = self.flat_ov {
            return v;
        }
        self.vars.push(Ty::I32);
        let v = Var((self.vars.len() - 1) as u32);
        self.flat_ov = Some(v);
        v
    }

    /// The variable carrying the base of the access being lowered out of its
    /// checks (one for the kernel: each access sets it before it reads it).
    fn flat_page_var(&mut self) -> Var {
        if let Some(v) = self.flat_pv {
            return v;
        }
        self.vars.push(Ty::I64);
        let v = Var((self.vars.len() - 1) as u32);
        self.flat_pv = Some(v);
        v
    }

    /// Lower into the cold section placed after the kernel body.
    fn cold(&mut self, f: impl FnOnce(&mut Self)) {
        let saved = std::mem::take(&mut self.body);
        let at = self.cold_blocks.len();
        f(self);
        let block = std::mem::replace(&mut self.body, saved);
        // Before the blocks F made itself: they use values it defines, and a
        // value must be defined above its use.
        self.cold_blocks.splice(at..at, block);
    }
}
