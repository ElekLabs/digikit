//! The load table from raw memory: the runtime's module entries (found through `DKRT_INDEX`), the DSP loader's ranges (`DKRT_DSP_RANGES`) and the
//! `dyndsp_info` table of the DSP loader, as a host reads them from an emulator or a device. One decoder for every host (the workbench uses it
//! through wasm). The layout of an entry is that of `ModuleEntry` (runtime/core/abi/src/module/entry.rs), the ranges' that of `DspColumn`
//! (runtime/core/src/rs/src/package/dsp/column.rs).
//!
//! The entries are in the arena, so the read has two steps: [`Loader::reads`] lists the first (the index, the host directory, the ranges, the info table, the
//! providers), and [`Loader::entry_reads`] lists the second from the index it got: one read of each entry's head at the address the index holds.
//!
//! The constants of the DSP placement come from the map header ([`Loader`], written by `patchkit apply`), not from the caller.

use crate::gen_host_dir::{HOST_DSP_RANGES, HOST_PROVIDERS};
use crate::host_dir::{self, SYM_HOST_DIR};
use crate::{Load, LoadTable};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// One module record: used, name[32], version, base, size, fini (13 words); the provider records are these, one after the other.
const STATE_RECORD: usize = 52;
/// A module entry: the magic ("MREC"), then the module record.
const ENTRY_MAGIC: u64 = 0x4d52_4543;
/// The bytes of an entry that the load table reads: the magic and the module record.
const ENTRY_HEAD: usize = 4 + STATE_RECORD;
/// `DspColumn`: `mod_off[REC_MAX]` and `mod_len[REC_MAX]` with `REC_MAX = REC_CEIL + PROVIDER_MAX` (the runtime's record ceiling, not the device's module limit; the
/// byte offset of a record's range in the area; length 0: no DSP part).
/// `dyndsp_info`: word 3 is the area, an L2 byte address.
const INFO_AREA: usize = 12;
const INFO_BYTES: usize = 16;

/// The symbols read for the load table, as in the patch plan.
pub const SYM_INDEX: &str = "DKRT_INDEX";
/// The ranges of the DSP loader, a static of the system package (`HOST_DSP_RANGES`).
pub const SYM_DSP: &str = "DKRT_DSP_RANGES";
pub const SYM_INFO: &str = "dyndsp_info";
/// The provider records (the files under `services/`): `Module` records like those of `DKRT_STATE`, without a header.
pub const SYM_PROVIDERS: &str = "DKRT_PROVIDERS";

/// What a host needs to read the load table of the image a map belongs to (key of a ship map).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Loader {
    /// Module slots of the runtime's tables.
    pub modules: u64,
    /// L2 memory: the byte address of the nominal base, and the software PC of the same place (`pc = sw + (byte - byte_base) / 2`).
    pub l2_byte_base: u64,
    pub l2_sw_base: u64,
    /// The image has the run-time DSP loader (`dyndsp_info`; its placement table `DKRT_DSP` is the system package's, found through the host directory).
    #[serde(default)]
    pub dsp: bool,
    /// Provider record slots of `DKRT_PROVIDERS`, a static of the system package (0: none, as in older ship maps).
    #[serde(default)]
    pub providers: u64,
    /// The runtime's record ceiling (`REC_CEIL`): the module records `DKRT_DSP` is laid out for, whatever the device's `modules` limit (0: as `modules`, as in older ship maps).
    #[serde(default)]
    pub rec_ceil: u64,
}

impl Loader {
    /// Module records of the runtime's arrays: the stride base of `DKRT_DSP`.
    fn ceil(&self) -> u64 {
        self.rec_ceil.max(self.modules)
    }
}

/// One range of memory to read: a symbol and the bytes from its address. A resident symbol is a symbol of the patch plan (`host_id` and `at` are `None`). A static of the system package
/// has none: `host_id` is its id in the host directory (`SYM_HOST_DIR`, read before it), and the address comes from [`crate::host_dir::HostDir::address`]; `symbol` then only names
/// the bytes in the snapshot. A module's entry has neither: `at` is its address, which the index gave ([`Loader::entry_reads`]).
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Read {
    pub symbol: Cow<'static, str>,
    pub len: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host_id: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
}

/// The name an entry has in a snapshot, by record number: the index decides how many there are, so no list of names caps the records.
fn entry_symbol(k: usize) -> String {
    format!("DKRT_ENTRY{k}")
}

/// Raw bytes by symbol name.
pub type Snapshot = BTreeMap<String, Vec<u8>>;

impl Loader {
    /// The ranges to read first, in the order [`decode_loads`] needs them. The directory comes before the package statics whose addresses it gives. The entries of
    /// the modules are the second step: [`Loader::entry_reads`], over the index this step reads.
    pub fn reads(&self) -> Vec<Read> {
        let resident = |symbol: &'static str, len| Read {
            symbol: Cow::Borrowed(symbol),
            len,
            host_id: None,
            at: None,
        };
        let package = |symbol: &'static str, len, id| Read {
            symbol: Cow::Borrowed(symbol),
            len,
            host_id: Some(id),
            at: None,
        };
        let mut r = vec![resident(SYM_INDEX, 4 * self.ceil())];
        if self.dsp || self.providers > 0 {
            r.push(resident(SYM_HOST_DIR, host_dir::BYTES));
        }
        if self.dsp {
            r.push(package(
                SYM_DSP,
                8 * (self.ceil() + self.providers),
                HOST_DSP_RANGES,
            ));
            r.push(resident(SYM_INFO, INFO_BYTES as u64));
        }
        if self.providers > 0 {
            r.push(package(
                SYM_PROVIDERS,
                STATE_RECORD as u64 * self.providers,
                HOST_PROVIDERS,
            ));
        }
        r
    }

    /// Everything a complete snapshot holds: the first reads, minus the package statics the snapshot's host directory does not publish (a core-only boot has no system
    /// package, so a reader cannot read them), then the entries its index names. What a reader's plan is checked against: one definition of the plan.
    pub fn expected(&self, snap: &Snapshot) -> Result<Vec<Read>, String> {
        let dir = snap.get(SYM_HOST_DIR).map(|b| host_dir::HostDir::parse(b));
        let mut out: Vec<Read> = self
            .reads()
            .into_iter()
            .filter(|r| match (r.host_id, &dir) {
                (None, _) => true,
                (Some(id), Some(Ok(d))) => d.address(id).is_ok(),
                (Some(_), _) => true,
            })
            .collect();
        out.extend(self.entry_reads(snap)?);
        Ok(out)
    }

    /// The second step of the read: the head of each entry that `snap` holds an address of in its index (`DKRT_INDEX`, big endian words, 0: no entry).
    pub fn entry_reads(&self, snap: &Snapshot) -> Result<Vec<Read>, String> {
        let index = snap
            .get(SYM_INDEX)
            .ok_or_else(|| format!("snapshot has no {SYM_INDEX}"))?;
        let mut out = vec![];
        for (k, w) in index.as_chunks::<4>().0.iter().enumerate() {
            let at = u64::from(u32::from_be_bytes(*w));
            if at == 0 {
                continue;
            }
            out.push(Read {
                symbol: Cow::Owned(entry_symbol(k)),
                len: ENTRY_HEAD as u64,
                host_id: None,
                at: Some(at),
            });
        }
        Ok(out)
    }

    /// Read the memory the load table is decoded from: `symbols` gives the address of each resident symbol (`patchkit addr` / the controller's `runtime.maps`), `peek` reads `len`
    /// bytes at an address. A package static is found through the host directory; an empty entry is the error "no package loaded". One procedure for a host that reads memory itself.
    pub fn collect<F>(
        &self,
        symbols: &BTreeMap<String, u64>,
        mut peek: F,
    ) -> Result<Snapshot, String>
    where
        F: FnMut(u64, u64) -> Result<Vec<u8>, String>,
    {
        let mut snap = Snapshot::new();
        for read in self.reads() {
            let at = match read.host_id {
                None => *symbols
                    .get(&*read.symbol)
                    .ok_or_else(|| format!("the image has no symbol {}", read.symbol))?,
                Some(id) => {
                    let dir = snap
                        .get(SYM_HOST_DIR)
                        .ok_or_else(|| format!("{SYM_HOST_DIR} was not read"))?;
                    host_dir::HostDir::parse(dir)
                        .and_then(|d| d.address(id))
                        .map_err(|e| e.to_string())? as u64
                }
            };
            snap.insert(read.symbol.to_string(), peek(at, read.len)?);
        }
        for read in self.entry_reads(&snap)? {
            let at = read.at.expect("an entry read has its address");
            snap.insert(read.symbol.to_string(), peek(at, read.len)?);
        }
        Ok(snap)
    }
}

fn word(b: &[u8], at: usize) -> u64 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as u64
}

/// The load of the used module record at byte `at` of `b` (no DSP base yet).
fn record_load(b: &[u8], at: usize) -> Load {
    let raw = &b[at + 4..at + 36];
    let id = String::from_utf8_lossy(&raw[..raw.iter().position(|&x| x == 0).unwrap_or(32)])
        .into_owned();
    Load {
        id,
        base: word(b, at + 40),
        size: word(b, at + 44),
        dsp_base: None,
        fini: Some(word(b, at + 48)).filter(|&f| f != 0),
    }
}

/// The bytes of a hex string.
pub fn parse_hex(s: &str) -> Result<Vec<u8>, String> {
    let s = s.trim();
    if !s.len().is_multiple_of(2) || !s.is_ascii() {
        return Err("hex: an even number of hex digits".into());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|_| "hex: bad digit".to_string()))
        .collect()
}

/// The load table of a snapshot. A module whose entry is in the snapshot (the head of the entry the index points to, [`Loader::entry_reads`]) and in use becomes a
/// [`Load`], and so does a used record of `DKRT_PROVIDERS` when the snapshot has it (a provider has no DSP part); with the DSP loader's ranges in the snapshot, a module
/// whose range has a length also gets `dsp_base`, the software PC where its DSP image starts (the record number is the index in the ranges).
pub fn decode_loads(loader: &Loader, snap: &Snapshot) -> Result<LoadTable, String> {
    let index = snap
        .get(SYM_INDEX)
        .ok_or_else(|| format!("snapshot has no {SYM_INDEX}"))?;
    if !index.len().is_multiple_of(4) {
        return Err(format!(
            "{SYM_INDEX}: {} bytes are not whole words",
            index.len()
        ));
    }
    let slots = index.len() / 4;
    // the ranges hold one pair per record of the runtime: `REC_CEIL` module records, then the provider slots (`mod_off[REC_MAX]`, `mod_len[REC_MAX]`)
    let recs = loader.ceil() as usize + loader.providers as usize;
    let dsp = match (snap.get(SYM_DSP), snap.get(SYM_INFO)) {
        (Some(d), Some(i)) => {
            if d.len() < 8 * recs || i.len() < INFO_BYTES {
                return Err(format!(
                    "{SYM_DSP} or {SYM_INFO} too short for {recs} records"
                ));
            }
            Some((d, word(i, INFO_AREA)))
        }
        _ => None,
    };
    let mut modules = vec![];
    for slot in 0..slots {
        let Some(entry) = snap.get(&entry_symbol(slot)) else {
            continue;
        };
        if entry.len() < ENTRY_HEAD || word(entry, 0) != ENTRY_MAGIC || word(entry, 4) == 0 {
            continue;
        }
        let mut load = record_load(entry, 4);
        if let Some((d, area)) = dsp {
            let off = word(d, 4 * slot);
            let len = word(d, 4 * (recs + slot));
            let byte = area + off;
            if len != 0 && area != 0 && byte >= loader.l2_byte_base {
                load.dsp_base = Some(loader.l2_sw_base + (byte - loader.l2_byte_base) / 2);
            }
        }
        modules.push(load);
    }
    if let Some(p) = snap.get(SYM_PROVIDERS) {
        if p.len() % STATE_RECORD != 0 {
            return Err(format!(
                "{SYM_PROVIDERS}: {} bytes are not whole records",
                p.len()
            ));
        }
        for at in (0..p.len()).step_by(STATE_RECORD) {
            if word(p, at) == 0 {
                continue;
            }
            modules.push(record_load(p, at));
        }
    }
    Ok(LoadTable { modules })
}
