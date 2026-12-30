//! The hash of what is flashed: every site that the `device` patch set writes in a stock firmware, with its address and bytes, and the DSP
//! image. The bytes of the placed objects are the object digests' (`object_digest`); here a pointer into them is written as the symbol it
//! names, because a release moves the runtime's functions (its identity record changes and the sections are ordered by content). The image
//! is made without its patch record, which lists module versions.

use patchkit::apply::{self, Options, PlanWrite};
use patchkit::error::*;
use patchkit::firmware::Firmware;
use patchkit::module::Library;
use patchkit::port::Registry;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub(super) fn of(stock: &[u8], reg: &Registry, lib: &Library, ids: &[String]) -> Result<String> {
    let options = Options {
        record: false,
        ..Options::default()
    };
    let applied = apply::apply_with(stock, reg, lib, ids, options)?;
    let stock_len = Firmware::parse(stock)?
        .main()
        .ok_or_else(|| err!("the stock firmware has no MAIN OS"))?
        .data
        .len();
    let image = Firmware::parse(&applied.syx)?;
    let main = image
        .main()
        .ok_or_else(|| err!("the image has no MAIN OS"))?;
    let base = u64::from(main.dest);
    let segments = dkpatchrecord::chain::read_segments(&main.data, base).map_err(|e| err!("{e}"))?;
    let bytes_at = |addr: u64, len: usize| -> Option<&[u8]> {
        if let Some(at) = addr.checked_sub(base).map(|at| at as usize)
            && at < stock_len
        {
            return main.data.get(at..at + len);
        }
        segments.iter().find_map(|(dest, payload, _)| {
            let at = addr.checked_sub(*dest)? as usize;
            payload.get(at..(at + len).min(payload.len()))
        })
    };

    // the plan names a symbol with its module's version (`id@version:name`)
    let mut symbols: BTreeMap<u64, &str> = BTreeMap::new();
    for (name, at) in &applied.plan.symbols {
        if let Some((_, symbol)) = name.split_once(':') {
            symbols.entry(*at).or_insert(symbol);
        }
    }
    let placed: Vec<&PlanWrite> = applied
        .plan
        .writes
        .iter()
        .filter(|w| w.cpu == apply::CF && w.kind == "place")
        .collect();
    // what a word names: a symbol, a byte of a placed thing that is no object, or else itself
    let name_of = |word: u32| -> Option<String> {
        let at = u64::from(word);
        let chunk = placed
            .iter()
            .find(|w| w.addr <= at && at < w.addr + w.len)?;
        symbols.get(&at).map(|s| s.to_string()).or_else(|| {
            (!chunk.what.starts_with("object in "))
                .then(|| format!("{}+{}", chunk.what, at - chunk.addr))
        })
    };
    let symbolic = |bytes: &[u8]| -> Vec<u8> {
        let mut out = vec![];
        let mut at = 0;
        while at < bytes.len() {
            let name = bytes
                .get(at..at + 4)
                .and_then(|w| name_of(u32::from_be_bytes([w[0], w[1], w[2], w[3]])));
            match name {
                Some(name) => {
                    out.extend_from_slice(format!("<{name}>").as_bytes());
                    at += 4;
                }
                None => {
                    out.extend_from_slice(&bytes[at..(at + 2).min(bytes.len())]);
                    at += 2;
                }
            }
        }
        out
    };

    let mut lines: Vec<Vec<u8>> = vec![];
    for w in &applied.plan.writes {
        if w.cpu != apply::CF || w.kind == "record" || w.what.starts_with("object in ") {
            continue;
        }
        // a place in new memory moves with the objects: only its content counts
        let at = if w.kind == "patch" { w.addr } else { 0 };
        let owner = w.owner.split('@').next().unwrap_or_default();
        let mut line = format!("{} {at:#x} {owner} {}\n", w.kind, w.what).into_bytes();
        let bytes = bytes_at(w.addr, w.len as usize)
            .ok_or_else(|| err!("{}: the image has no bytes at {:#x}", w.what, w.addr))?;
        line.extend(symbolic(bytes));
        lines.push(line);
    }
    lines.sort();
    let mut hash = Sha256::new();
    for line in &lines {
        hash.update((line.len() as u64).to_be_bytes());
        hash.update(line);
    }
    // the DSP code is not reordered by a release: whole
    if let Some(dsp) = image.dsp() {
        hash.update(&dsp.data);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}
