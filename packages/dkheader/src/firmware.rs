//! The firmware items of a port or bound file: `BIND` (the sites a service is bound to), `FW` (the stock image identity), `FWNAMES`, `SITES` and `TAILS`.

use crate::{
    package_header::u32_at, table::tag, HeaderError, PackageHeader, TailRecipe, TAIL_BYTES,
};

/// Bytes of one `FWNAMES` item and of one `SITES` item.
pub const NAME_BYTES: usize = 12;
pub const SITE_BYTES: usize = 20;
/// Bit 0 of the flags of a `FWNAMES` or `SITES` item: the name or hook is absent on this firmware.
pub const FLAG_ABSENT: u8 = 1;
/// Bits 1 and 2 of the flags of a `SITES` item (bit 3 is [`FLAG_RELAY`], bits 4 and 5 are the [`RelayPolicy`], bits 6 and 7 are reserved): the context the firmware code at the site runs in ([`site_context`]). The installer waits for the tasks to be parked before it
/// writes or restores a [`CTX_TASK`] site at run time. A hook with no declared context packs as 0, which is [`CTX_TASK`]: the safe default.
pub const FLAG_CTX_SHIFT: u8 = 1;
pub const FLAG_CTX_MASK: u8 = 0b11 << FLAG_CTX_SHIFT;
/// The code at the site can be in progress in a task of a priority below the UI task's (the BgWorker, the console task): the UI task can preempt it between two
/// instructions. Value 0, so a flags byte that names no context means this.
pub const CTX_TASK: u8 = 0;
/// The code at the site runs only in the UI task (its message loop and the views it dispatches).
pub const CTX_UI: u8 = 1;
/// The code at the site is never in flight while the UI task runs: it runs in a task of a priority above the UI task's (the engine task, priority 8), which the UI task cannot
/// preempt, or in an interrupt handler (same class, same rule: neither can be inside the site while the UI task runs, so the installer never waits for it).
pub const CTX_ABOVE_UI: u8 = 2;
/// The code at the site is entered from an interrupt handler (the LFO tick, vector 191). The installer treats it like [`CTX_ABOVE_UI`]; a live reload of a service that has such a
/// hook is refused (`E_BOOT_ONLY`), since no task can be parked out of an interrupt entry.
pub const CTX_IRQ: u8 = 3;
/// One task the installer's park gate waits for before it writes a [`CTX_TASK`] site: its name (what a port hook's `readers` lists), the port-file names of its TCB and of its
/// wait place, and how to get from the place to the waiter word.
pub struct ParkTask {
    pub name: &'static str,
    pub tcb: &'static [u8],
    pub wait: &'static [u8],
    /// The place holds a pointer to the wait object (the waiter word is at `*place + off`) instead of being the object.
    pub indirect: bool,
    pub off: u32,
    /// Offset (from the object) of a word that is zero until the firmware creates the task; 0: the task always exists.
    pub made: u32,
}

/// The tasks that reach a `task` hook (finding u0-entry-contexts, section 3), the one list: the runtime loader reads them into park records, patchkit's `readers` check
/// accepts only their names.
pub const PARK_TASKS: [ParkTask; 2] = [
    // the BgWorker: the cell holds the object, the job semaphore is at object + 0x14, its waiter word 4 after
    ParkTask {
        name: "bgworker",
        tcb: b"cf.rtos.value.bgworker.tcb",
        wait: b"cf.rtos.value.bgworker.cell",
        indirect: true,
        off: 0x18,
        made: 0,
    },
    // the console task: the queue it pops, whose semaphore (queue + 8) has its waiter at queue + 0xc. The firmware creates the task (and builds the queue: the buffer pointer at
    // queue + 0x14) only on a unit with its serial-console flag, so on other units the queue stays zero and no task exists
    ParkTask {
        name: "console",
        tcb: b"cf.rtos.value.console.tcb",
        wait: b"cf.rtos.value.console.queue",
        indirect: false,
        off: 0xc,
        made: 0x14,
    },
];
/// Bit 3 of the flags of a `SITES` item: the site is installed through the core site relay (a resident stub) instead of a jump into the service. Older readers ignore the bit.
pub const FLAG_RELAY: u8 = 1 << 3;
/// Bits 4 and 5 of the flags of a `SITES` item: the [`RelayPolicy`] of a relay site. 0 is `Single`, so a port file that never wrote the bits keeps the one-owner rule; older readers ignore them.
pub const FLAG_POLICY_SHIFT: u8 = 4;
pub const FLAG_POLICY_MASK: u8 = 0b11 << FLAG_POLICY_SHIFT;
/// Bits 6 and 7 of the flags of a `SITES` item: reserved, 0 today (a reader that finds one set refuses the site, as it did for the bits above bit 3 before the policy took bits 4 and 5).
pub const FLAG_RESERVED_MASK: u8 = 0b11 << 6;

/// How the rows of a relay site are walked and how many owners it takes (docs/plans/site-relay.md 3.12). A fact of the site, from the port's `policy`: what the firmware expects of the call.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum RelayPolicy {
    /// At most one owner; a second one is refused (`E_PLAN_OWNER`). The row's answer is applied.
    #[default]
    Single = 0,
    /// Many owners, in callback order; the first row that answers other than Continue ends the walk and its answer is applied.
    Chain = 1,
    /// Many owners; every row runs and the answer is Continue (a row may still edit the frame).
    All = 2,
}

impl RelayPolicy {
    /// The policy of a `SITES` flags byte; `None` for the reserved value 3.
    pub fn from_flags(flags: u8) -> Option<RelayPolicy> {
        match (flags & FLAG_POLICY_MASK) >> FLAG_POLICY_SHIFT {
            0 => Some(RelayPolicy::Single),
            1 => Some(RelayPolicy::Chain),
            2 => Some(RelayPolicy::All),
            _ => None,
        }
    }

    /// The flag bits of this policy, in place.
    pub fn flags(self) -> u8 {
        (self as u8) << FLAG_POLICY_SHIFT
    }

    /// How many owners a site of this policy takes: one for `Single`, a row of the row pool for each owner otherwise (`RELAY_ROWS`, the most the pool holds; whether a cell is free is the
    /// installer's plan, so the pool is the one limit of rows).
    pub fn owners(self) -> u32 {
        match self {
            RelayPolicy::Single => 1,
            RelayPolicy::Chain | RelayPolicy::All => crate::RELAY_ROWS,
        }
    }

    /// The word of the policy in a relay entry's descriptor (`DESC_POLICY` of runtime/core/src/cf/relay.s).
    pub fn word(self) -> u32 {
        self as u32
    }

    /// The policy of a stored policy byte (`self as u8`); `None` for a value no policy has.
    pub fn from_byte(byte: u8) -> Option<RelayPolicy> {
        match byte {
            0 => Some(RelayPolicy::Single),
            1 => Some(RelayPolicy::Chain),
            2 => Some(RelayPolicy::All),
            _ => None,
        }
    }

    /// The name a port declaration writes (`policy = "chain"`).
    pub fn parse(name: &str) -> Option<RelayPolicy> {
        match name {
            "single" => Some(RelayPolicy::Single),
            "chain" => Some(RelayPolicy::Chain),
            "all" => Some(RelayPolicy::All),
            _ => None,
        }
    }
}

/// The context of a `SITES` item (its flags bits 1 and 2): [`CTX_TASK`], [`CTX_UI`], [`CTX_ABOVE_UI`] or [`CTX_IRQ`]. A runtime older than `CTX_IRQ` reads 3 as task, the safe side.
pub fn site_context(flags: u8) -> u8 {
    (flags & FLAG_CTX_MASK) >> FLAG_CTX_SHIFT
}
/// The kinds of a `FWNAMES` item: a firmware name (`dk_fw_<hash>`) and an exit (`dk_exit_<hash>_<n>`).
pub const NAME_FW: u8 = 0;
pub const NAME_EXIT: u8 = 1;
/// The kinds of a `SITES` item: a raw site, the two whose displaced bytes the runtime copies from flash (a tail and a stock path) and a patch site.
pub const SITE_RAW: u8 = 0;
pub const SITE_TAIL: u8 = 1;
pub const SITE_STOCK: u8 = 2;
/// The kind of a `SITES` item that is a patch site: plain bytes (`len` 1, 2 or 4) at `addr` that a service replaces with its own value; `check` is of the stock bytes. No copy is made.
pub const SITE_PATCH: u8 = 3;
/// The lengths a patch may have.
pub const PATCH_LENS: [u16; 3] = [1, 2, 4];

/// Bytes of one `FW` item (the first 8 bytes of the stock firmware's SHA-256).
pub const FW_BYTES: usize = 8;

/// Most stock bytes of one `BIND` item.
pub const BIND_STOCK_MAX: usize = 64;
/// Bytes of the fixed part of one `BIND` item.
pub const BIND_HEAD: usize = 16;

/// One `BIND` item as the packer writes it: the site (name hash), its firmware address, the offset of the trampoline in the image and the stock
/// bytes of the site (at most [`BIND_STOCK_MAX`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bind<'a> {
    pub site: u32,
    pub addr: u32,
    pub tramp: u32,
    pub stock: &'a [u8],
}
/// One `BIND` item as read from a checked table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BindRef<'a> {
    pub site: u32,
    pub addr: u32,
    pub len: u32,
    pub tramp: u32,
    pub stock: &'a [u8],
}

/// Bytes of the `BIND` item with `n` stock bytes.
pub(crate) fn bind_item_bytes(n: usize) -> usize {
    BIND_HEAD + n.div_ceil(4) * 4
}

/// One `FWNAMES` item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NameRec {
    pub hash: u32,
    pub addr: u32,
    /// The exit number of a kind 1 item (0: the end of the site); 0 for a name.
    pub n: u16,
    pub kind: u8,
    pub flags: u8,
}

/// One `SITES` item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SiteRec {
    pub hash: u32,
    pub addr: u32,
    pub len: u16,
    pub kind: u8,
    pub flags: u8,
    pub check: [u8; 8],
}

/// One `TAILS` item: the recipe of a relay site's tail, by the hash of the hook.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TailRec {
    pub hash: u32,
    pub recipe: TailRecipe,
}

/// Whether the `count` `BIND` items of the entry `body` (each the head and the stock bytes padded to 4) fill it exactly and none has more stock bytes than the format allows.
pub(crate) fn bind_entry_ok(body: &[u8], count: usize) -> Result<(), HeaderError> {
    let len = body.len();
    let mut g = 0;
    for _ in 0..count {
        if len - g < BIND_HEAD {
            return Err(HeaderError::Size);
        }
        let sl = u32_at(body, g + 8) as usize;
        if sl > BIND_STOCK_MAX {
            return Err(HeaderError::Count);
        }
        g += bind_item_bytes(sl);
        if g > len {
            return Err(HeaderError::Size);
        }
    }
    if g != len {
        return Err(HeaderError::Size);
    }
    Ok(())
}

impl<'a> PackageHeader<'a> {
    /// How many `BIND` items the table has.
    pub fn bind_count(&self) -> usize {
        self.count(tag::BIND)
    }

    /// How many `FW` items the table has (a bound file has one).
    pub fn fw_count(&self) -> usize {
        self.count(tag::FW)
    }

    /// `FW` item `i`: the first 8 bytes of the stock firmware's SHA-256; `None` outside the entry.
    pub fn fw(&self, i: usize) -> Option<[u8; FW_BYTES]> {
        let (n, body) = self.entry(tag::FW)?;
        if i >= n {
            return None;
        }
        let mut out = [0u8; FW_BYTES];
        out.copy_from_slice(&body[FW_BYTES * i..FW_BYTES * (i + 1)]);
        Some(out)
    }

    /// How many `FWNAMES` items the table has.
    pub fn name_count(&self) -> usize {
        self.count(tag::FWNAMES)
    }

    /// `FWNAMES` item `i`; `None` outside the entry. (Fixed-size array reads, no slice indexing: the runtime calls it and a bounds check is code.)
    pub fn name(&self, i: usize) -> Option<NameRec> {
        let (n, b) = self.entry(tag::FWNAMES)?;
        if i >= n {
            return None;
        }
        let c: &[u8; NAME_BYTES] = b
            .get(NAME_BYTES * i..NAME_BYTES * (i + 1))?
            .try_into()
            .ok()?;
        Some(NameRec {
            hash: u32::from_be_bytes([c[0], c[1], c[2], c[3]]),
            addr: u32::from_be_bytes([c[4], c[5], c[6], c[7]]),
            n: u16::from_be_bytes([c[8], c[9]]),
            kind: c[10],
            flags: c[11],
        })
    }

    /// The `FWNAMES` item of `kind` (`NAME_FW`, `NAME_EXIT`), `hash` and exit number `n`: a plain index loop (the runtime calls it for every import).
    pub fn find_name(&self, kind: u8, hash: u32, n: u16) -> Option<NameRec> {
        let mut i = 0;
        while let Some(x) = self.name(i) {
            if x.hash == hash && x.kind == kind && x.n == n {
                return Some(x);
            }
            i += 1;
        }
        None
    }

    /// How many `SITES` items the table has.
    pub fn site_count(&self) -> usize {
        self.count(tag::SITES)
    }

    /// `SITES` item `i`; `None` outside the entry.
    pub fn site(&self, i: usize) -> Option<SiteRec> {
        let (n, b) = self.entry(tag::SITES)?;
        if i >= n {
            return None;
        }
        let c: &[u8; SITE_BYTES] = b
            .get(SITE_BYTES * i..SITE_BYTES * (i + 1))?
            .try_into()
            .ok()?;
        Some(SiteRec {
            hash: u32::from_be_bytes([c[0], c[1], c[2], c[3]]),
            addr: u32::from_be_bytes([c[4], c[5], c[6], c[7]]),
            len: u16::from_be_bytes([c[8], c[9]]),
            kind: c[10],
            flags: c[11],
            check: [c[12], c[13], c[14], c[15], c[16], c[17], c[18], c[19]],
        })
    }

    /// The `SITES` item of the hook `hash`.
    pub fn find_site(&self, hash: u32) -> Option<SiteRec> {
        let mut i = 0;
        while let Some(x) = self.site(i) {
            if x.hash == hash {
                return Some(x);
            }
            i += 1;
        }
        None
    }

    /// How many `TAILS` items the table has.
    pub fn tail_count(&self) -> usize {
        self.count(tag::TAILS)
    }

    /// `TAILS` item `i`; `None` outside the entry or for a malformed recipe.
    pub fn tail(&self, i: usize) -> Option<TailRec> {
        let (n, b) = self.entry(tag::TAILS)?;
        if i >= n {
            return None;
        }
        let c = b.get(TAIL_BYTES * i..TAIL_BYTES * (i + 1))?;
        Some(TailRec {
            hash: u32::from_be_bytes([c[0], c[1], c[2], c[3]]),
            recipe: TailRecipe::read(&c[4..])?,
        })
    }

    /// The `TAILS` item of the hook `hash`.
    pub fn find_tail(&self, hash: u32) -> Option<TailRec> {
        let mut i = 0;
        while let Some(x) = self.tail(i) {
            if x.hash == hash {
                return Some(x);
            }
            i += 1;
        }
        None
    }

    /// `BIND` item `i`; `None` outside the entry.
    pub fn bind(&self, i: usize) -> Option<BindRef<'a>> {
        let (n, body) = self.entry(tag::BIND)?;
        if i >= n {
            return None;
        }
        let mut at = 0usize;
        let mut k = 0;
        while k < i {
            at += bind_item_bytes(u32_at(body, at + 8) as usize);
            k += 1;
        }
        let len = u32_at(body, at + 8);
        Some(BindRef {
            site: u32_at(body, at),
            addr: u32_at(body, at + 4),
            len,
            tramp: u32_at(body, at + 12),
            stock: &body[at + BIND_HEAD..at + BIND_HEAD + len as usize],
        })
    }
}

#[cfg(test)]
mod tests;
